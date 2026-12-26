//! What a form changes in the file of a panel, and what stays as somebody wrote it.

use std::path::Path;

use flab_factory::{Mistake, Tool, check_draft, read_draft, write_draft};
use serde_json::{Value, json};

fn docs(tool: &str) -> String {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/extensions.md");
    let docs = std::fs::read_to_string(docs).unwrap();
    let docs = docs.split_once("\n## A panel\n").unwrap().1;
    let start = format!("```yaml\n# tools/{tool}/extension.yaml\n");
    let (_, rest) = docs.split_once(&start).unwrap();
    rest.split_once("```").unwrap().0.to_owned()
}

fn cost() -> Value {
    json!({
        "kind": "tool",
        "title": "Cost by factory",
        "inputs": { "product": "flab/product" },
        "query": {
            "from": "flab/run",
            "where": { "product": "{product}" },
            "group": "factory",
            "measure": { "sum": "cost" }
        },
        "show": "bars"
    })
}

fn pods() -> Value {
    json!({
        "kind": "tool",
        "title": "Pods",
        "inputs": { "product": "flab/product" },
        "selects": { "pod": "k8s/pod" },
        "commands": { "pods": "kubectl get pods --namespace={product} -o json" },
        "query": { "from": "pods", "sort": "metadata.name" },
        "show": { "list": {
            "title": "metadata.name", "state": "status.phase", "id": "metadata.name"
        } }
    })
}

/// Changes the draft of a text, and gives back the new text and the comments that are gone.
fn change(text: &str, change: impl FnOnce(&mut Value)) -> (String, Vec<String>) {
    let mut draft = read_draft(text).unwrap();
    change(&mut draft);
    let written = write_draft(Some(text), &draft).unwrap();
    (written.text, written.lost)
}

#[test]
fn a_new_file_is_what_the_docs_say() {
    for (tool, draft) in [("cost", cost()), ("pods", pods())] {
        let written = write_draft(None, &draft).unwrap();
        assert_eq!(written.text, docs(tool));
        assert_eq!(read_draft(&written.text).unwrap(), draft);
    }
}

#[test]
fn the_order_of_the_parts_does_not_matter() {
    let backwards = |value: &Value| {
        let fields = value.as_object().unwrap().iter().rev();
        let fields = fields.map(|(key, value)| (key.clone(), value.clone()));
        Value::Object(fields.collect())
    };
    let mut draft = backwards(&cost());
    draft["query"] = backwards(&draft["query"]);
    assert_eq!(write_draft(None, &draft).unwrap().text, docs("cost"));
}

const COMMENTED: &str = r##"# What each factory costs.
kind: tool   # always
title: 'Cost by factory'   # short

# Follows the product.
inputs: {product: flab/product}
query:
    # Only ours
    from: flab/run
    where: { product: {product} } # the one that is selected
    group: factory # not the version

    measure: { sum: cost }

# Blocks are in docs/blocks.md
show: bars
"##;

#[test]
fn what_stays_the_same_is_not_touched() {
    let (text, lost) = change(COMMENTED, |_| {});
    assert_eq!(text, COMMENTED);
    assert!(lost.is_empty());

    let (text, lost) = change(COMMENTED, |draft| {
        draft["title"] = json!("What we spend");
        draft["query"]["group"] = json!({ "started": "day" });
        draft["query"]["since"] = json!("7d");
        draft["query"]["limit"] = json!("10");
        draft["show"] = json!({ "line": { "format": "money", "empty": "Nothing: yet" } });
        draft["selects"] = json!({ "run": "flab/run" });
    });
    let expected = r##"# What each factory costs.
kind: tool   # always
title: What we spend   # short

# Follows the product.
inputs: {product: flab/product}
selects: { run: flab/run }
query:
    # Only ours
    from: flab/run
    where: { product: {product} } # the one that is selected
    since: 7d
    group: { started: day } # not the version

    measure: { sum: cost }
    limit: 10

# Blocks are in docs/blocks.md
show:
  line: { format: money, empty: "Nothing: yet" }
"##;
    assert_eq!(text, expected);
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn a_comment_that_goes_away_is_named() {
    let (text, lost) = change(COMMENTED, |draft| {
        draft["query"].as_object_mut().unwrap().remove("group");
        draft["show"] = json!("number");
    });
    assert_eq!(lost, ["# not the version"]);
    assert!(!text.contains("group"));
    assert!(text.contains("# Only ours\n    from: flab/run\n"));

    let block = "kind: tool\ntitle: A\nquery:\n  from: flab/run\n  where:\n    # these two\n    state:\n      - failed # bad\n      - unknown\nshow: { table: { columns: [title] } }\n";
    let (text, lost) = change(block, |draft| {
        draft["query"]["where"]["state"] = json!(["unknown"]);
    });
    assert!(
        text.contains("    # these two\n    state:\n      - unknown\nshow"),
        "{text}"
    );
    assert_eq!(lost, ["# bad"]);
}

#[test]
fn a_file_in_another_shape_is_written_anew_and_says_what_is_lost() {
    let braces = "{ kind: tool, title: A, # why\n  query: { from: flab/run }, show: { table: { columns: [title] } } }\n";
    let (text, lost) = change(braces, |draft| draft["title"] = json!("B"));
    assert_eq!(
        text,
        "kind: tool\ntitle: B\nquery: { from: flab/run }\nshow:\n  table: { columns: [title] }\n"
    );
    assert_eq!(lost, ["# why"]);
}

/// Every value has to come back as it was, whatever is in it and wherever it stands.
#[test]
fn any_text_survives() {
    let texts = [
        "a: b",
        "a #b",
        "#a",
        "- a",
        "-a",
        "-",
        "--",
        "---",
        "...",
        "?",
        ": a",
        "a:",
        "a'b",
        "\"a\"",
        "\\",
        "a\\nb",
        "a\nb",
        "\ta",
        " a",
        "a ",
        "[a]",
        "a, b",
        "{a}",
        "{a",
        "a}",
        "&a",
        "*a",
        "!a",
        "|",
        ">",
        "%a",
        "@a",
        "`a`",
        "~",
        "null",
        "yes",
        "1.0",
        "=",
        "<<",
        "é",
        "\u{200b}a",
        "a\u{202e}b",
        "\u{85}",
        "🦀",
        "a\r\nb",
        "\u{feff}a",
        "\u{7f}",
        "a\u{a0}",
        "http://a.example/#b",
        "key: [",
        "- - a",
    ];
    for text in texts {
        let mut draft = cost();
        draft["title"] = json!(text);
        draft["query"]["where"] = json!({ "state": text, "title": [text, "b"] });
        draft["inputs"] = json!({ text: text });
        draft["show"] = json!({ "table": { "columns": [text, { "field": text, "title": text }] } });
        for before in [None, Some(COMMENTED)] {
            let written = write_draft(before, &draft);
            let written = written.unwrap_or_else(|| panic!("{text:?} can't be written"));
            assert_eq!(
                read_draft(&written.text).unwrap(),
                draft,
                "{}",
                written.text
            );
            if before.is_some() {
                assert!(written.lost.is_empty(), "{text:?}: {:?}", written.lost);
            }
        }
    }
}

#[test]
fn windows_line_ends_stay() {
    let text = COMMENTED.replace('\n', "\r\n");
    let (changed, lost) = change(&text, |draft| draft["query"]["since"] = json!("7d"));
    assert!(changed.contains("    since: 7d\r\n    group"));
    assert!(!changed.replace("\r\n", "").contains(['\r', '\n']));
    assert!(lost.is_empty());
}

#[test]
fn a_mistake_is_said_in_the_words_of_the_form() {
    let folder = tempfile::tempdir().unwrap();
    let ask = |draft: Value| check_draft(&draft, folder.path()).unwrap_err().remove(0);
    let said = |mistake: &Mistake| {
        let path = mistake.path.join(" ");
        format!("{path}: {} {}", mistake.message, mistake.fix)
    };
    let mut draft = cost();
    draft["title"] = json!("");
    assert_eq!(
        said(&ask(draft)),
        "title: This is empty. Write a value for it."
    );

    // A command's lines need to be told apart by something.
    let list = json!({"kind": "tool", "title": "Pods", "commands": {"pods": "echo []"},
                      "query": {"from": "pods"}, "show": "list"});
    assert_eq!(
        said(&ask(list)),
        "show list title: Which field is the title? Choose it under “First line”."
    );

    // What is noted on work items takes one press, at the line that asks for it.
    let board = json!({"kind": "tool", "title": "Requests", "query": {"from": "flab/ticket"},
    "show": {"board": {"columns": [
        {"title": "New", "where": {"answered": "no"}},
        {"title": "To close", "where": {"waiting_for": "close"}},
    ]}}});
    let mistake = ask(board);
    assert_eq!(mistake.reads, Some("flab/work"));
    assert_eq!(
        said(&mistake),
        "show board columns 1 where waiting_for: “waiting_for” comes from your work items, \
         which this panel doesn't read yet. Press “Also read my work items”."
    );
}

#[test]
fn a_mistake_names_its_part_and_most_are_in_the_words_of_the_check() {
    let folder = tempfile::tempdir().unwrap();
    let mistakes = |change: &dyn Fn(&mut Value)| {
        let mut draft = cost();
        change(&mut draft);
        let mistakes = check_draft(&draft, folder.path()).unwrap_err();
        let paths: Vec<_> = mistakes.iter().map(|one| one.path.join(" ")).collect();
        paths
    };
    let mut draft = cost();
    draft["query"]["group"] = json!("factroy");
    let text = write_draft(None, &draft).unwrap().text;
    let check = Tool::parse(&text, Path::new("extension.yaml")).unwrap_err();
    let form = check_draft(&draft, folder.path()).unwrap_err();
    assert_eq!(
        (&form[0].message, &form[0].fix),
        (&check[0].message, &check[0].fix)
    );
    assert_eq!(
        mistakes(&|draft| draft["query"]["group"] = json!("factroy")),
        ["query group"]
    );
    assert_eq!(
        mistakes(&|draft| draft["query"]["where"] =
            json!({ "product": "{product}", "state": ["failed", "bad"] })),
        ["query where state 1"]
    );
    assert_eq!(
        mistakes(&|draft| draft["query"]["where"] = json!({ "state": "failed" })),
        ["inputs"]
    );
    assert_eq!(
        mistakes(&|draft| draft["show"] = json!({ "bars": { "format": "mony", "limit": "x" } })),
        ["show bars format", "show bars limit"]
    );
    assert_eq!(mistakes(&|draft| draft["show"] = json!("line")), ["show"]);
    assert!(check_draft(&cost(), folder.path()).is_ok());
}

#[test]
fn a_file_that_is_no_yaml_says_why() {
    for (text, expected) in [
        ("a: [", "isn't valid YAML"),
        ("kind: tool\nkind: tool\n", "here twice"),
        ("- a\n", "Expected the fields"),
        ("", "nothing here"),
        ("title: &a x\ninputs: *a\n", "alias"),
    ] {
        let problems = read_draft(text).unwrap_err();
        assert!(problems[0].message.contains(expected), "{problems:?}");
    }
}
