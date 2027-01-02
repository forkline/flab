//! The files of `workspaces/`: what they say, and that a mistake costs only what it is about.

use std::{collections::BTreeMap, fs, os::unix::fs::symlink, path::Path};

use flab_factory::{
    Place, Source, Tool, Workspace, WorkspacePanel, check, check_workspace_name, read_workspace,
    workspace_files,
};

const GOOD: &str = "title: Requests
note: What others ask.
layout:
  columns:
    - width: 2
      panels:
        - { id: list, tool: flab/run-list }
    - panels:
        - id: run
          tool: flab/run-viewer
          height: 2
          inputs: { run: { follow: list.run }, product: { follow: workspace.product } }
        - { id: pods, tool: local/pods, inputs: { product: { pin: billing }, run: none } }
";

fn read(text: &str) -> (Option<Workspace>, Vec<String>) {
    let (workspace, problems) = read_workspace(text, Path::new("workspaces/x.yaml"));
    let problems = problems
        .into_iter()
        .map(|problem| {
            let line = problem.line.unwrap_or(0);
            format!("{line}: {} {}", problem.message, problem.fix)
        })
        .collect();
    (workspace, problems)
}

fn panels(workspace: &Workspace) -> BTreeMap<&str, &WorkspacePanel> {
    workspace
        .columns
        .iter()
        .flat_map(|column| &column.panels)
        .map(|place| match place {
            Place::Panel(panel) => (panel.id.as_str(), &**panel),
            _ => panic!("a panel"),
        })
        .collect()
}

/// The panels of the first column, each of which has a place of its own.
fn first_column(workspace: &Workspace) -> Vec<&WorkspacePanel> {
    workspace.columns[0]
        .panels
        .iter()
        .map(|place| match place {
            Place::Panel(panel) => &**panel,
            _ => panic!("a panel"),
        })
        .collect()
}

fn input<'a>(panel: &'a WorkspacePanel, name: &str) -> &'a Source {
    &panel.inputs.iter().find(|(one, _)| one == name).unwrap().1
}

fn with_panels(entries: &str) -> String {
    format!("title: x\nlayout:\n  columns:\n    - panels:\n{entries}")
}

#[test]
fn a_file_says_where_tools_are_and_what_they_follow() {
    let (workspace, problems) = read(GOOD);
    assert_eq!(problems, Vec::<String>::new());
    let workspace = workspace.unwrap();
    assert_eq!(workspace.title.as_deref(), Some("Requests"));
    assert_eq!(workspace.columns[0].width, Some(2));
    assert_eq!(workspace.columns[1].width, None);
    let panels = panels(&workspace);
    assert_eq!(panels["run"].height, 2);
    assert_eq!(panels["list"].height, 1);
    let follow = Source::Follow {
        panel: "list".to_owned(),
        name: "run".to_owned(),
    };
    assert_eq!(*input(panels["run"], "run"), follow);
    assert_eq!(*input(panels["run"], "product"), Source::Product);
    assert_eq!(*input(panels["pods"], "run"), Source::None);
}

#[test]
fn without_a_layout_there_is_nothing_to_show() {
    for text in [
        "title: [",
        "title: x",
        "title: x\nlayout: 3",
        "title: x\nlayout: { columns: 3 }",
        "- one",
    ] {
        let (workspace, problems) = read(text);
        assert!(workspace.is_none(), "{text}");
        assert!(!problems.is_empty(), "{text}");
    }
}

#[test]
fn a_mistake_costs_only_what_it_is_about() {
    let (workspace, problems) = read(&with_panels(
        "        - { id: a, tool: flab/run-list }
        - { id: b, tool: nope }
        - { tool: flab/run-list }
        - { id: a, tool: flab/run-list }
        - { id: workspace, tool: flab/run-list }
        - { id: c, tool: flab/run-list, height: 200 }
        - 7
",
    ));
    let workspace = workspace.unwrap();
    let all = first_column(&workspace);
    let shown: Vec<_> = all.iter().map(|panel| panel.tool.is_some()).collect();
    assert_eq!(shown, [true, false, true, true, true, true, false]);
    assert!(all[1].mistake.is_some() && all[6].mistake.is_some());
    // A place that can't be followed still has an id of its own.
    assert_eq!(all[2].id, "#3");
    assert_eq!(all[3].id, "#4");
    assert_eq!(all[4].id, "#5");
    assert_eq!(all[5].height, 1);
    assert_eq!(problems.len(), 6, "{problems:#?}");
}

#[test]
fn an_unknown_field_is_said_and_the_rest_counts() {
    let text = "title: x\nnotte: y\nlayout:\n  columns:\n    - widht: 3\n      panels: []\n";
    let (workspace, problems) = read(text);
    assert_eq!(
        problems,
        [
            "2: `notte` isn't a field of a workspace. Did you mean `note`?",
            "5: `widht` isn't a field of a column. Did you mean `width`?",
        ]
    );
    assert_eq!(workspace.unwrap().columns[0].width, Some(3));
}

#[test]
fn tabs_columns_within_panels_and_the_order_on_a_phone() {
    let (workspace, problems) = read(&format!(
        "phone: [b, a, nobody]\n{}",
        with_panels(
            "        - height: 2
          tabs:
            - { id: a, tool: flab/run-list }
            - { id: b, tool: flab/run-viewer, inputs: { run: { follow: a.run } } }
        - columns:
            - width: 2
              panels: [{ id: c, tool: flab/run-list }]
            - panels:
                - columns:
                    - panels: [{ id: d, tool: flab/run-list }]
                    - panels: [{ columns: [{ panels: [] }] }]
"
        )
    ));
    let workspace = workspace.unwrap();
    assert_eq!(workspace.phone, ["b", "a"]);
    let ids: Vec<_> = workspace
        .panels()
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    assert_eq!(ids, ["a", "b", "c", "d"]);
    let places = &workspace.columns[0].panels;
    assert!(matches!(&places[0], Place::Tabs { tabs, height: 2 } if tabs.len() == 2));
    assert!(matches!(&places[1], Place::Columns { columns, .. } if columns[0].width == Some(2)));
    assert_eq!(problems.len(), 2, "{problems:#?}");
    assert!(problems[1].contains("at most 3 deep"), "{problems:?}");
    assert!(problems[0].contains("`nobody`"), "{problems:?}");
}

#[test]
fn what_flows_has_no_columns_within_its_columns() {
    let (workspace, problems) = read(&format!(
        "flows: true\n{}",
        with_panels(
            "        - columns:
            - panels: [{ id: a, tool: flab/run-list }]
        - { id: q, tabs: [] }
"
        )
    ));
    let workspace = workspace.unwrap();
    assert!(workspace.flows);
    assert_eq!(first_column(&workspace)[0].id, "a");
    assert_eq!(problems.len(), 3, "{problems:#?}");
}

#[test]
fn what_flows_is_not_joined() {
    let panels = with_panels("        - { id: a, tool: flab/run-list }\n");
    let (workspace, problems) = read(&format!("joined: true\n{panels}"));
    assert!(workspace.unwrap().joined);
    assert_eq!(problems.len(), 0, "{problems:#?}");

    let (workspace, problems) = read(&format!("joined: true\nflows: true\n{panels}"));
    let workspace = workspace.unwrap();
    assert!(workspace.flows && !workspace.joined);
    assert!(problems[0].contains("can't be joined"), "{problems:?}");
}

#[test]
fn only_some_tools_can_stay_out_while_empty() {
    let (workspace, problems) = read(&with_panels(
        "        - { id: a, tool: flab/notes, when_empty: hidden }
        - { id: b, tool: flab/run-list, when_empty: hidden }
        - { id: c, tool: flab/automations, when_empty: gone }
",
    ));
    let workspace = workspace.unwrap();
    let hidden: Vec<_> = first_column(&workspace)
        .iter()
        .map(|one| one.hidden_when_empty)
        .collect();
    assert_eq!(hidden, [true, false, false]);
    assert_eq!(problems.len(), 2, "{problems:#?}");
}

#[test]
fn an_input_that_follows_nothing_or_itself_shows_nothing() {
    let (workspace, problems) = read(&with_panels(
        "        - { id: a, tool: flab/x, inputs: { run: { follow: b.run } } }
        - { id: b, tool: flab/x, inputs: { run: { follow: c.run } } }
        - { id: c, tool: flab/x, inputs: { run: { follow: a.run } } }
        - { id: d, tool: flab/x, inputs: { run: { follow: a.run }, work: { follow: gone.work } } }
        - { id: e, tool: flab/x, inputs: { run: { follow: e.run }, two: follow, three: {} } }
",
    ));
    let workspace = workspace.unwrap();
    let panels = panels(&workspace);
    for id in ["a", "b", "c", "e"] {
        assert!(
            matches!(input(panels[id], "run"), Source::Broken { why } if why.contains("circle"))
        );
    }
    // Who follows one in a circle isn't in it.
    assert!(matches!(input(panels["d"], "run"), Source::Follow { .. }));
    assert!(
        matches!(input(panels["d"], "work"), Source::Broken { why } if why.contains("isn't a panel"))
    );
    assert!(matches!(input(panels["e"], "two"), Source::Broken { .. }));
    assert!(matches!(input(panels["e"], "three"), Source::Broken { .. }));
    assert_eq!(problems.len(), 7, "{problems:#?}");
    assert!(problems[0].starts_with("5:"), "{problems:#?}");
}

#[test]
fn twenty_panels_and_no_more() {
    let entries: String = (1..=21)
        .map(|at| format!("        - {{ id: p{at}, tool: flab/run-list }}\n"))
        .collect();
    let (workspace, problems) = read(&with_panels(&entries));
    assert_eq!(workspace.unwrap().panels().len(), 20);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("at most 20"), "{problems:?}");
}

#[test]
fn twenty_inputs_for_a_panel_and_no_more() {
    let inputs: Vec<_> = (1..=3_500)
        .map(|at| format!("i{at}: {{ follow: b.x }}"))
        .collect();
    let (workspace, problems) = read(&with_panels(&format!(
        "        - {{ id: a, tool: flab/x, inputs: {{ {} }} }}
        - {{ id: b, tool: flab/x, inputs: {{ z: {{ follow: a.x }} }} }}
",
        inputs.join(", ")
    )));
    assert_eq!(workspace.unwrap().panels()[0].inputs.len(), 20);
    // One for the rest, and one for each that goes round in a circle.
    assert_eq!(problems.len(), 22);
}

#[test]
fn a_title_is_one_line_of_at_most_60() {
    let long = "a".repeat(61);
    let (workspace, problems) = read(&format!("title: {long}\nlayout: {{ columns: [] }}"));
    assert_eq!(workspace.unwrap().title.unwrap().len(), 60);
    assert_eq!(problems.len(), 1);
    let (workspace, problems) = read("title: \"one\\ntwo\"\nlayout: { columns: [] }");
    assert_eq!(workspace.unwrap().title.as_deref(), Some("one"));
    assert_eq!(problems.len(), 1);
}

#[test]
fn names_that_no_file_can_have() {
    for name in [
        "tools",
        "repository",
        "setup",
        "settings",
        "ready",
        "my dash",
        &"a".repeat(51),
    ] {
        assert!(
            check_workspace_name(name, Path::new("x")).is_some(),
            "{name}"
        );
    }
    for name in ["requests", "today", "work", "runs", "factories"] {
        assert!(
            check_workspace_name(name, Path::new("x")).is_none(),
            "{name}"
        );
    }
}

#[test]
fn only_files_that_are_really_there_are_read() {
    let flab = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.yaml"), "title: secret-token").unwrap();
    let folder = flab.path().join("workspaces");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("big.yaml"), "#".repeat(100_001)).unwrap();
    fs::create_dir(folder.join("dir.yaml")).unwrap();
    fs::write(folder.join("notes.md"), "no workspace").unwrap();
    symlink(outside.path().join("secret.yaml"), folder.join("out.yaml")).unwrap();

    let (files, problems) = workspace_files(flab.path());
    assert!(problems.is_empty());
    let said: Vec<_> = files
        .iter()
        .map(|file| {
            (
                file.name.as_str(),
                file.text.as_ref().unwrap_err().message.clone(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("big", "This file is larger than 100 KB.".to_owned()),
            ("dir", "This isn't a file.".to_owned()),
            (
                "out",
                "This is a link, and Flab only reads files that are really there.".to_owned()
            ),
        ]
    );

    // Nor through a folder that is a link.
    fs::remove_dir_all(&folder).unwrap();
    symlink(outside.path(), &folder).unwrap();
    let (files, problems) = workspace_files(flab.path());
    assert!(files.is_empty());
    assert_eq!(problems.len(), 1);
}

#[test]
fn flab_check_reads_the_folder() {
    let flab = tempfile::tempdir().unwrap();
    fs::create_dir(flab.path().join("workspaces")).unwrap();
    let write = |name: &str, text: &str| {
        fs::write(flab.path().join("workspaces").join(name), text).unwrap();
    };
    write("good.yaml", "title: x\nlayout: { columns: [] }\n");
    let report = check(flab.path());
    assert_eq!((report.workspaces, report.problems.len()), (1, 0));
    // A tool that isn't there is no mistake of the file.
    write(
        "good.yaml",
        &with_panels("        - { id: a, tool: local/nothing }\n"),
    );
    assert!(check(flab.path()).problems.is_empty());
    write("tools.yaml", "title: x\nlayout: { columns: [] }\n");
    write("bad.yaml", "title: x\n");
    let report = check(flab.path());
    assert_eq!(report.workspaces, 3);
    assert_eq!(report.problems.len(), 2, "{:#?}", report.problems);
}

const OWN: &str = "        - id: waiting
          title: Waiting runs
          inputs: { product: { kind: flab/product, follow: workspace.product } }
          selects: { run: flab/run }
          query: { from: flab/run, where: { state: waiting, product: '{product}' } }
          show: list
";

#[test]
fn a_panel_without_code_is_read_like_the_one_in_a_folder() {
    let (workspace, problems) = read(&with_panels(OWN));
    assert_eq!(problems, Vec::<String>::new());
    let workspace = workspace.unwrap();
    let panel = workspace.panels()[0];
    assert_eq!(panel.tool.as_deref(), Some("local/x.waiting"));
    assert_eq!(*input(panel, "product"), Source::Product);
    let folder = Tool::parse(
        "kind: tool
title: Waiting runs
inputs: { product: flab/product }
selects: { run: flab/run }
query: { from: flab/run, where: { state: waiting, product: '{product}' } }
show: list
",
        Path::new("extension.yaml"),
    )
    .unwrap();
    assert_eq!(panel.own.as_deref(), Some(&folder));
}

#[test]
fn what_a_panel_without_code_can_not_do_says_what_to_do_instead() {
    let of = |panel: &str| {
        let (workspace, problems) = read(&with_panels(&format!("        - {panel}\n")));
        let panel = workspace.unwrap().panels()[0].clone();
        assert!(panel.own.is_none() && panel.tool.is_none() && panel.mistake.is_some());
        problems.join(" ")
    };
    let folder = "Give it a folder in `tools/`";
    let commands = of("{ id: a, commands: { look: ls }, query: { from: look }, show: list }");
    assert!(commands.contains(folder), "{commands}");
    let from = of("{ id: a, query: { from: look }, show: list }");
    assert!(
        from.contains("isn't a kind") && from.contains(folder),
        "{from}"
    );
    let both = of("{ id: a, tool: flab/x, query: { from: flab/run }, show: list }");
    assert!(both.contains("has both"), "{both}");
    let kind = of(
        "{ id: a, inputs: { p: { follow: workspace.product } }, query: { from: flab/run }, show: list }",
    );
    assert!(kind.contains("doesn't say its `kind`"), "{kind}");
    let half = of("{ id: a, query: { from: flab/run } }");
    assert!(half.contains("needs `show` too"), "{half}");
    let id = of("{ query: { from: flab/run }, show: list }");
    assert!(id.contains("id"), "{id}");
}

#[test]
fn a_note_of_a_work_item_needs_the_line_that_says_so() {
    let panel = |reads: &str| {
        with_panels(&format!(
            "        - id: tickets
          {reads}
          query: {{ from: flab/ticket, where: {{ waiting_for: close }} }}
          show: list
"
        ))
    };
    let (workspace, problems) = read(&panel(""));
    assert!(workspace.unwrap().panels()[0].own.is_none());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert!(
        problems[0].ends_with("Add the line `reads: [flab/work]`."),
        "{problems:#?}"
    );
    let (workspace, problems) = read(&panel("reads: [flab/work]"));
    assert_eq!(problems, Vec::<String>::new());
    let workspace = workspace.unwrap();
    let own = workspace.panels()[0].own.as_ref().unwrap();
    assert_eq!(own.reads, ["flab/work", "flab/ticket"]);
}

/// Comparing each with all others took many seconds, and the recovery screen reads such a file each
/// time it is shown.
#[test]
fn many_thousand_fields_take_no_longer_than_reading_them() {
    let few = |count: usize| (0..count).map(|at| format!("k{at}:\n")).collect::<String>();
    let time = |text: &str| {
        let from = std::time::Instant::now();
        assert!(read(text).1.len() > 1_000);
        from.elapsed()
    };
    let (small, large) = (few(1_500), few(12_000));
    let small = (0..5).map(|_| time(&small)).min().unwrap();
    let large = (0..3).map(|_| time(&large)).min().unwrap();
    // Eight times as many. With each compared with all others, it would be 64 times as long.
    assert!(large < small * 30, "{small:?}, then {large:?}");
}

#[test]
fn flabs_own_workspaces_are_files_without_a_mistake() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../flab-core/src/workspaces");
    for name in flab_factory::OWN_WORKSPACES {
        let file = folder.join(format!("{name}.yaml"));
        let text = fs::read_to_string(&file).unwrap();
        let (workspace, problems) = read_workspace(&text, &file);
        assert_eq!(problems, [], "{name}");
        assert!(!workspace.unwrap().panels().is_empty(), "{name}");
    }
}
