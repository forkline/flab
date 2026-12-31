use std::collections::BTreeMap;
use std::path::Path;

use flab_factory::{read_draft, read_workspace, write_yaml};
use serde_json::{Value, json};

use super::{Arrangement, merged, shareable};

const BEFORE: &str = "\
# Ours.
title: Requests
note: What others ask.
layout:
  columns:
    # The list.
    - panels:
        - { id: list, tool: flab/run-list }
    - width: 2
      panels:
        - id: run
          tool: flab/run-viewer
          inputs: { run: { follow: list.run } } # as picked
        - { id: pods, tool: local/pods, inputs: { product: { pin: billing } } }
";

/// What the page keeps for these panels.
fn arranged(columns: Value, phone: &[&str]) -> Arrangement {
    serde_json::from_value(json!({"base": "b", "columns": columns, "phone": phone})).unwrap()
}

fn write(before: &str, arranged: &Arrangement) -> (String, Vec<String>) {
    let mut out = Vec::new();
    let shared = |id: &str, _: Option<&str>| id == "billing";
    let draft = read_draft(before).unwrap();
    let wanted = merged(
        draft,
        arranged,
        ("x", &Default::default()),
        &shared,
        &mut out,
    );
    (write_yaml(Some(before), &wanted).unwrap().text, out)
}

fn panel(id: &str, tool: &str, inputs: Value) -> Value {
    json!({"id": id, "tool": tool, "height": 1, "inputs": inputs})
}

fn same_again() -> Value {
    let follow = json!({"run": {"from": "follow", "panel": "list", "name": "run"}});
    json!([
        {"panels": [panel("list", "flab/run-list", json!({}))]},
        {"width": 2, "panels": [
            panel("run", "flab/run-viewer", follow),
            panel("pods", "local/pods", json!({"product": {"from": "pin", "id": "billing"}})),
        ]},
    ])
}

#[test]
fn what_says_the_same_changes_nothing() {
    let (text, out) = write(BEFORE, &arranged(same_again(), &["list", "run", "pods"]));
    assert_eq!(text, BEFORE);
    assert!(out.is_empty());
}

#[test]
fn a_new_order_keeps_comments_and_leaves_out_what_is_only_here() {
    let mut columns = same_again();
    let pods = columns[1]["panels"].as_array_mut().unwrap().remove(1);
    columns[0]["panels"].as_array_mut().unwrap().push(pods);
    columns[1]["panels"][0]["inputs"]["run"] = json!({"from": "pin", "id": "run-1a2b"});
    let (text, out) = write(BEFORE, &arranged(columns, &["list", "pods", "run"]));
    for kept in ["# Ours.", "# The list.", "# as picked", "follow: list.run"] {
        assert!(text.contains(kept), "{kept} is gone:\n{text}");
    }
    assert!(!text.contains("run-1a2b"), "{text}");
    assert!(!text.contains("phone"), "{text}");
    assert_eq!(out.len(), 1);
    assert!(out[0].contains("run-1a2b"));
    let (read, problems) = read_workspace(&text, Path::new("workspaces/x.yaml"));
    assert!(problems.is_empty(), "{problems:?}");
    let ids: Vec<_> = read
        .unwrap()
        .panels()
        .iter()
        .map(|p| p.id.clone())
        .collect();
    assert_eq!(ids, ["list", "pods", "run"]);
}

#[test]
fn only_what_others_have_is_shared() {
    let flab = tempfile::tempdir().unwrap();
    for folder in ["products/billing/notes", "factories/build", "connections"] {
        std::fs::create_dir_all(flab.path().join(folder)).unwrap();
    }
    for file in [
        "products/billing/product.yaml",
        "products/billing/notes/why.md",
        "connections/team.yaml",
    ] {
        std::fs::write(flab.path().join(file), "").unwrap();
    }
    let has = |id, connection| shareable(flab.path(), id, connection);
    assert!(has("billing", None));
    assert!(has("billing/why", None));
    assert!(has("build", None));
    assert!(has("github.com/acme/shop", None));
    assert!(has("acme/shop#318", Some("team")));
    assert!(!has("acme/shop#318", Some("mine")));
    assert!(!has("run-1a2b", None));
    assert!(!has("w_1a2b", None));
    assert!(!has("/home/somebody/shop", None));
    assert!(!has("~/shop", None));
    assert!(!has("../billing", None));
}

#[test]
fn a_panel_without_code_stays_what_the_file_says() {
    let before = "title: X\nlayout:\n  columns:\n    - panels:\n        - id: open\n          \
                  inputs: { product: { kind: flab/product, follow: workspace.product } }\n          \
                  query: { from: flab/work, where: { product: \"{product}\" } }\n          show: list\n";
    let mut open = panel("open", "local/x.open", json!({"product": {"from": "none"}}));
    open["height"] = json!(3);
    let gone = panel("gone", "local/x.gone", json!({}));
    let columns = json!([{"panels": [open, gone]}]);
    let (text, out) = write(before, &arranged(columns, &["open", "gone"]));
    for said in ["query:", "kind: flab/product", "follow: none", "height: 3"] {
        assert!(text.contains(said), "{said} is missing:\n{text}");
    }
    assert!(!text.contains("local/x"), "{text}");
    assert_eq!(out.len(), 1, "{out:?}");
    let (_, problems) = read_workspace(&text, Path::new("workspaces/x.yaml"));
    assert!(problems.is_empty(), "{problems:?}");
}

/// A panel that was made in the page says its title in its own part. What was arranged says none.
#[test]
fn a_panel_without_code_keeps_its_title() {
    let made = |title: Option<&str>| {
        let mut entry = json!({"id": "asked", "query": {"from": "flab/work"}, "show": "list"});
        if let Some(title) = title {
            entry["title"] = json!(title);
        }
        BTreeMap::from([("asked".to_owned(), entry)])
    };
    let columns = json!([{"panels": [panel("asked", "local/x.asked", json!({}))]}]);
    let columns = arranged(columns, &["asked"]);
    let written = |before: &str, own| {
        let mut out = Vec::new();
        let draft = read_draft(before).unwrap();
        let wanted = merged(draft, &columns, ("x", &own), &|_, _| false, &mut out);
        assert!(out.is_empty(), "{out:?}");
        write_yaml(Some(before), &wanted).unwrap().text
    };
    let empty = "title: X\nlayout:\n  columns: []\n";
    let text = written(empty, made(Some("Asked for")));
    assert!(text.contains("title: Asked for"), "{text}");
    let text = written(empty, made(None));
    assert_eq!(text.matches("title:").count(), 1, "{text}");

    // Once the file has the panel, what it says counts: a new title, or none any more.
    let said = "title: X\nlayout:\n  columns:\n    - panels:\n        - id: asked\n          \
                query: { from: flab/work }\n          show: list\n";
    let titled = format!("{said}          title: Ours\n");
    let text = written(&titled, made(Some("Asked for")));
    assert_eq!(text, titled);
    let text = written(said, made(Some("Asked for")));
    assert_eq!(text, said);
}

/// The rest of its part goes into the file as it is.
#[test]
fn all_that_a_panel_made_here_says_goes_into_the_file() {
    let entry = json!({
        "id": "asked",
        "title": "Asked for",
        "inputs": {"product": {"kind": "flab/product", "follow": "workspace.product"}},
        "selects": {"ticket": "flab/ticket"},
        "reads": ["flab/work"],
        "settings": {"label": {"title": "Label", "value": "bug"}},
        "query": {"from": "flab/ticket"},
        "show": "list",
    });
    let mut asked = panel("asked", "local/x.asked", json!({}));
    asked["height"] = json!(2);
    asked["hidden_when_empty"] = json!(true);
    let columns = arranged(json!([{"panels": [asked]}]), &["asked"]);
    let own = BTreeMap::from([("asked".to_owned(), entry.clone())]);
    let empty = json!({"title": "X", "layout": {"columns": []}});
    let wanted = merged(empty, &columns, ("x", &own), &|_, _| false, &mut Vec::new());
    let mut said = entry;
    said["height"] = json!("2");
    said["when_empty"] = json!("hidden");
    assert_eq!(wanted["layout"]["columns"][0]["panels"][0], said);
}

/// The title of a tool with a folder is its own, so one that was taken away stays away.
#[test]
fn a_title_that_was_taken_from_a_tool_leaves_the_file() {
    let before = BEFORE.replace("- id: run\n", "- id: run\n          title: What it did\n");
    let (text, _) = write(&before, &arranged(same_again(), &["list", "run", "pods"]));
    assert_eq!(text, BEFORE);
}

#[test]
fn a_ticked_value_goes_where_the_panel_says_its_values() {
    let mut places = json!([{"tabs": [
        {"id": "a", "tool": "local/a"},
        {"id": "b", "query": {}, "settings": {"period": {"title": "P"}}},
    ]}]);
    let tick = |panel: &str, name: &str| super::Tick {
        panel: panel.to_owned(),
        name: name.to_owned(),
    };
    assert!(super::put_value(&mut places, &tick("a", "period"), "30d"));
    assert!(super::put_value(&mut places, &tick("b", "period"), "7d"));
    assert!(!super::put_value(&mut places, &tick("b", "other"), "x"));
    assert!(!super::put_value(&mut places, &tick("c", "period"), "x"));
    assert_eq!(
        places,
        json!([{"tabs": [
            {"id": "a", "tool": "local/a", "settings": {"period": "30d"}},
            {"id": "b", "query": {}, "settings": {"period": {"title": "P", "value": "7d"}}},
        ]}])
    );
}
