//! Panels: tools without code. What their queries mean is tested in `flab-core`.

use std::fs;
use std::path::Path;

use flab_factory::{Group, Measure, Only, Query, Show, Since, SinceSaid, Step, Tool};
use serde_json::json;

const COST: &str = "\
kind: tool
title: Cost by factory
inputs: { product: flab/product }
query:
  from: flab/run
  where: { product: \"{product}\", state: [succeeded, failed] }
  since: 30d
  group: factory
  measure: { sum: cost }
  sort: -cost
  limit: 10
show: bars
";

const PODS: &str = "\
kind: tool
title: Pods
inputs: { product: flab/product }
selects: { pod: k8s/pod }
commands:
  pods: kubectl get pods --namespace={product} -o json
query: { from: pods, where: { status.phase: Running } }
show:
  list:
    title: metadata.name
    note: status.startTime
    format: time
    state: status.phase
    id: metadata.uid
    tones: { Pending: attention }
";

fn parse(text: &str) -> Result<Tool, Vec<String>> {
    Tool::parse(text, Path::new("x")).map_err(|problems| {
        let said = problems.iter().map(|problem| {
            let line = problem.line.unwrap_or_default();
            format!("{line}: {} {}", problem.message, problem.fix)
        });
        said.collect()
    })
}

/// The only problem of a panel that has these lines after its title.
fn problem(rest: &str) -> String {
    let said = parse(&format!("kind: tool\ntitle: x\n{rest}")).unwrap_err();
    let [said] = said.as_slice() else {
        panic!("{rest}\n{said:#?}")
    };
    said.clone()
}

fn show_of(rest: &str) -> serde_json::Value {
    let tool = parse(&format!("kind: tool\ntitle: x\n{rest}")).unwrap();
    json!(tool.panel.unwrap().show)
}

#[test]
fn a_panel_with_everything() {
    let tool = parse(COST).unwrap();
    // It reads what it asks for, without saying so.
    assert_eq!(tool.reads, ["flab/run"]);
    let panel = tool.panel.clone().unwrap();
    let text = |text: &str| text.to_owned();
    assert_eq!(
        panel.query,
        Query {
            from: text("flab/run"),
            only: Only {
                values: [
                    (text("product"), vec![text("{product}")]),
                    (text("state"), vec![text("succeeded"), text("failed")]),
                ]
                .into(),
                ..Only::default()
            },
            since: Some(SinceSaid::Time(Since::Days(30))),
            group: Some(Group::By(text("factory"))),
            measure: Some(Measure::Sum(text("cost"))),
            sort: Some(text("-cost")),
            limit: Some(10),
        }
    );
    // Money, because that is what `cost` holds.
    assert_eq!(json!(panel.show), json!({"bars": {"format": "money"}}));

    // What Flab keeps of it says the same as the file.
    let kept = json!(tool);
    assert_eq!(kept["panel"]["query"]["since"], "30d");
    assert_eq!(kept["panel"]["query"]["measure"], json!({"sum": "cost"}));
    assert_eq!(serde_json::from_value::<Tool>(kept).unwrap(), tool);
}

#[test]
fn a_panel_with_a_command() {
    let tool = parse(PODS).unwrap();
    assert!(tool.reads.is_empty());
    let panel = tool.panel.unwrap();
    assert_eq!(panel.values, ["product"]);
    let Show::List(list) = panel.show else {
        panic!("{:?}", panel.show)
    };
    assert_eq!(list.id.as_deref(), Some("metadata.uid"));
    assert_eq!(list.format.as_deref(), Some("time"));
    assert_eq!(list.tones["Pending"], "attention");
}

#[test]
fn an_input_can_be_without_quotes() {
    let quoted = parse(COST).unwrap();
    let plain = parse(&COST.replace("\"{product}\"", "{product}")).unwrap();
    assert_eq!(quoted, plain);
}

#[test]
fn flab_fills_in_what_follows_from_the_query() {
    assert_eq!(
        show_of("query: { from: flab/run }\nshow: list"),
        json!({"list": {"title": "title", "state": "state"}})
    );
    assert_eq!(
        show_of(
            "query: { from: flab/run, group: factory, measure: { average: seconds } }\nshow: list"
        ),
        json!({"list": {"title": "factory", "note": "seconds", "format": "duration"}})
    );
    assert_eq!(
        show_of(
            "query: { from: flab/run }\nshow: { table: { columns: [title, state, started, seconds] } }"
        ),
        json!({"table": {"columns": [
            {"field": "title"},
            {"field": "state", "state": true},
            {"field": "started", "format": "time"},
            {"field": "seconds", "format": "duration"},
        ]}})
    );
    assert_eq!(
        show_of("query: { from: flab/run, group: { started: week } }\nshow: table"),
        json!({"table": {"columns": [
            {"field": "started", "format": "date"},
            {"field": "count"},
        ]}})
    );
    let query =
        parse("kind: tool\ntitle: x\nquery: { from: a/b, group: { at: week } }\nshow: line");
    let group = query.unwrap().panel.unwrap().query.group.unwrap();
    assert_eq!((group.field(), group.step()), ("at", Some(Step::Week)));
}

#[test]
fn mistakes_in_a_query() {
    for (query, expected) in [
        (
            "{ from: flab/run, group: factroy }",
            "3: A `flab/run` has no field `factroy`. Did you mean `factory`?",
        ),
        (
            "{ from: flab/run, where: { sate: failed } }",
            "3: A `flab/run` has no field `sate`. Did you mean `state`?",
        ),
        (
            "{ from: flab/run, where: { state: finished } }",
            "3: The `state` of a `flab/run` is never `finished`. Use one of: `queued`, `running`, `waiting`, `unknown`, `succeeded`, `failed`, `cancelled`.",
        ),
        (
            "{ from: flab/run, where: { state: [failed, canceled] } }",
            "3: The `state` of a `flab/run` is never `canceled`. Did you mean `cancelled`?",
        ),
        (
            "{ from: flab/run, measure: { sum: title } }",
            "3: `title` isn't a number. Use one of: `cost`, `tokens`, `seconds`.",
        ),
        (
            "{ from: flab/run, measure: { avrage: cost } }",
            "3: Flab can't work out `avrage`. Did you mean `average`?",
        ),
        (
            "{ from: flab/run, measure: cost }",
            "3: `measure` doesn't say what to work out. Write `measure: count`, or one of `sum`, `average`, `min` and `max` with a field, such as `measure: { sum: cost }`.",
        ),
        (
            "{ from: flab/run, group: started }",
            "3: `started` is a time, so it doesn't work in `group` like this. Say how: `group: { started: day }`.",
        ),
        (
            "{ from: flab/run, group: { factory: day } }",
            "3: `factory` isn't a time, so it has no days or weeks. Write `group: factory`.",
        ),
        (
            "{ from: flab/run, group: { started: month } }",
            "3: Flab can't group by `month`. Use one of: `day`, `week`.",
        ),
        (
            "{ from: flab/run, group: cost }",
            "3: `cost` is a number, so it doesn't work in `group` like this. Use a field with a text, such as `product`.",
        ),
        (
            "{ from: flab/run, where: { started: 2026-12-23 } }",
            "3: `started` is a time, so it doesn't work in `where` like this. Write `{ older_than: 30d }`, or use `since` for what is new enough.",
        ),
        (
            "{ from: flab/run, since: yesterday }",
            "3: `yesterday` isn't a time that Flab can count back. Write hours, days or weeks as `24h`, `7d` or `4w`, up to 1000 of them.",
        ),
        (
            "{ from: flab/product, since: 7d }",
            "3: Flab doesn't know since when there is a `flab/product`. Remove `since`.",
        ),
        (
            "{ from: flab/run, group: factory, sort: cost }",
            "3: A row here has no `cost`, only what is grouped and measured. Use one of: `factory`, `count`.",
        ),
        (
            "{ from: flab/run, limit: 5000 }",
            "3: `limit` can't be `5000`. Write a whole number from 1 to 1000.",
        ),
        (
            "{ from: flab/evidence }",
            "3: There is no list of every `flab/evidence`, so a panel can't show one. Use `flab/run`, `flab/conversation`, `flab/work`, `flab/product` or `flab/ticket`, or a kind that a tool adds.",
        ),
        (
            "{ from: run }",
            "3: There is no kind or command `run`. Did you mean `flab/run`?",
        ),
        (
            "{ from: flab/run, filter: { state: failed } }",
            "3: `filter` isn't a field of `query`. Remove it. The fields are `from`, `where`, `since`, `group`, `measure`, `sort`, `limit`.",
        ),
        (
            "{ from: flab/run, where: { product: \"{product}\" } }",
            "3: This panel has no input `product`. Add it, for example `inputs: { product: flab/product }`.",
        ),
        (
            "{ where: { state: failed } }",
            "3: `from` is missing from `query`. Add it, for example `from: flab/run`.",
        ),
    ] {
        let show = "show: { table: { columns: [title] } }";
        let show = if query.contains("group") || query.contains("measure") {
            "show: table"
        } else {
            show
        };
        let said = problem(&format!("query: {query}\n{show}"));
        assert_eq!(said, expected, "{query}");
    }
}

#[test]
fn mistakes_in_how_it_is_shown() {
    for (text, expected) in [
        (
            "query: { from: flab/run, group: factory }\nshow: pie",
            "4: A panel can't show a `pie`. Use one of: `bars`, `line`, `table`, `list`, `board`, `number`.",
        ),
        (
            "query: { from: flab/run }\nshow: bars",
            "4: `bars` needs a bar for each group, and this query has none. Add a `group`, for example `group: factory`.",
        ),
        (
            "query: { from: flab/run, group: factory }\nshow: line",
            "4: `line` needs values over time, and this query has none. Group it by day or week, for example `group: { started: day }`.",
        ),
        (
            "query: { from: flab/run, group: factory }\nshow: number",
            "4: `number` shows one value, and this query has one for each group. Remove `group`, or show `bars`.",
        ),
        (
            "query: { from: flab/run }\nshow: number",
            "4: `number` shows one value, and this query has none. Add a `measure`, for example `measure: count`.",
        ),
        (
            "query: { from: flab/run }\nshow: table",
            "4: `columns` is missing from `table`. Say which fields to show, for example `show: { table: { columns: [title, state] } }`.",
        ),
        (
            "query: { from: flab/run }\nshow: { table: { columns: [title, stat] } }",
            "4: A `flab/run` has no field `stat`. Did you mean `state`?",
        ),
        (
            "query: { from: flab/run }\nshow: { table: { columns: [{ field: cost, format: dollars }] } }",
            "4: There is no format `dollars`. Use one of: `number`, `compact`, `money`, `percent`, `duration`, `date`, `time`, `age`.",
        ),
        (
            "query: { from: a/pod }\nshow: list",
            "4: Flab doesn't know which field to show as the title. Say it, for example `show: { list: { title: name } }`.",
        ),
        (
            "query: { from: flab/run }\nshow: { list: { id: title } }",
            "4: Flab knows the id of what a row stands for. Remove `id`. It is only for what a command prints.",
        ),
        (
            "query: { from: flab/run }",
            "3: A tool with `query` needs `show` too. Add it, for example `show: bars`.",
        ),
        (
            "show: bars",
            "3: A tool with `show` needs `query` too. Add it, for example `query: { from: flab/run, group: factory }`.",
        ),
    ] {
        assert_eq!(problem(text), expected, "{text}");
    }
}

#[test]
fn a_board_knows_the_states_of_flab() {
    let board = |rest: &str| show_of(rest)["board"].clone();
    let work = "query: { from: flab/work }\nshow: board";
    assert_eq!(
        board(work),
        json!({"columns": "state", "order": ["open", "closed"], "title": "title"})
    );
    // With other columns, a card says its state.
    let by_product = "query: { from: flab/work }\nshow: { board: { columns: product } }";
    assert_eq!(
        board(by_product),
        json!({"columns": "product", "title": "title", "state": "state"})
    );
    let runs =
        "query: { from: flab/run }\nshow: { board: { order: [waiting, running], note: started } }";
    assert_eq!(
        board(runs),
        json!({
            "columns": "state", "order": ["waiting", "running"], "title": "title",
            "note": "started", "format": "time",
        })
    );
    let command = "query: { from: pods }\ncommands: { pods: list-pods }\nselects: { pod: a/pod }\n\
                   show: { board: { columns: status.phase, order: [Pending], title: name, id: name } }";
    assert_eq!(
        board(command),
        json!({"columns": "status.phase", "order": ["Pending"], "title": "name", "id": "name"})
    );

    // It counts all of them, unless somebody wants fewer.
    let limit = |rest: &str| {
        let tool = parse(&format!("kind: tool\ntitle: x\n{rest}")).unwrap();
        // What Flab keeps of it says the same.
        assert_eq!(serde_json::from_value::<Tool>(json!(tool)).unwrap(), tool);
        tool.panel.unwrap().query.limit
    };
    assert_eq!(limit(work), Some(1_000));
    assert_eq!(limit(&work.replace(" }", ", limit: 5 }")), Some(5));
    assert_eq!(limit("query: { from: flab/work }\nshow: list"), None);
}

#[test]
fn mistakes_in_a_board() {
    for (text, expected) in [
        (
            "query: { from: flab/product }\nshow: board",
            "4: `columns` is missing from `board`. Say which field makes the columns, for example `show: { board: { columns: state, title: name } }`.",
        ),
        (
            "query: { from: flab/run }\nshow: { board: { columns: [title, state] } }",
            "4: `columns` of a `board` should be one field. Write one field, such as `columns: state`, or a list of lines with a `title` and `where`.",
        ),
        (
            "query: { from: flab/run }\nshow: { board: { columns: stat } }",
            "4: A `flab/run` has no field `stat`. Did you mean `state`?",
        ),
        (
            "query: { from: flab/run }\nshow: { board: { columns: cost } }",
            "4: `cost` is a number, so it doesn't work in `columns` like this. Use a field with a text, such as `product`.",
        ),
        (
            "query: { from: flab/run }\nshow: { board: { columns: started } }",
            "4: `started` is a time, so it doesn't work in `columns` like this. Use a field with a text, such as `state`.",
        ),
        (
            "query: { from: flab/work }\nshow: { board: { order: [open, done] } }",
            "4: The `state` of a `flab/work` is never `done`. Use one of: `open`, `closed`.",
        ),
        (
            "query: { from: flab/work }\nshow: { board: { order: [] } }",
            "4: `order` is empty. List at least one.",
        ),
        (
            "query: { from: a/pod }\nshow: { board: { columns: phase } }",
            "4: Flab doesn't know which field to show as the title. Say it, for example `show: { board: { columns: status, title: name } }`.",
        ),
        (
            "query: { from: flab/run, group: factory }\nshow: { board: { columns: factory } }",
            "4: `board` shows the things themselves, and this query only has values. Remove `group` and `measure`, or show `bars`.",
        ),
    ] {
        assert_eq!(problem(text), expected, "{text}");
    }
}

#[test]
fn mistakes_in_the_rest_of_a_panel() {
    let list = "query: { from: flab/run }\nshow: list";
    for (text, expected) in [
        (
            format!("{list}\nreads: [flab/run]"),
            "5: `reads` is only for a tool with code, and this is a panel. Remove it. A panel reads what `from` says.",
        ),
        (
            format!("{list}\nrequests: [flab/run.cancel]"),
            "5: `requests` is only for a tool with code, and this is a panel. Remove it, or write the tool with code.",
        ),
        (
            format!("{list}\ninputs: {{ product: flab/product }}"),
            "5: Nothing uses the input `product`, so the panel wouldn't follow it. Use it, for example `where: { product: \"{product}\" }`, or remove it.",
        ),
        (
            format!("{list}\nselects: {{ product: flab/product }}"),
            "5: A row here stands for a `flab/run`, not for a `flab/product`. Write `selects: { product: flab/run }`.",
        ),
        (
            "query: { from: flab/run, group: factory }\nshow: bars\nselects: { run: flab/run }".to_owned(),
            "5: A row here doesn't stand for one thing. Remove `selects`.",
        ),
        (
            "query: { from: flab/run, measure: count }\nshow: number\nselects: { run: flab/run }".to_owned(),
            "5: Nobody can select anything in a `line` or a `number`. Remove `selects`, or use `bars`, `table`, `list` or `board`.",
        ),
        (
            "query: { from: flab/run, where: { product: \"{run}\" } }\nshow: list\ninputs: { run: flab/run }".to_owned(),
            "3: `product` is a `flab/product`, but the input `run` is a `flab/run`. Use an input of the kind `flab/product`.",
        ),
        (
            "query: { from: pods }\nshow: { list: { title: name } }\ncommands: { pods: 'pods --in={space}' }".to_owned(),
            "5: The command `pods` needs a value for `space`, but the panel has no input with that name. Add it, for example `inputs: { space: flab/product }`.",
        ),
        (
            "query: { from: pdos }\nshow: { list: { title: name } }\ncommands: { pods: list-pods }".to_owned(),
            "3: There is no kind or command `pdos`. Did you mean `pods`?",
        ),
        (
            "query: { from: pods }\nshow: { list: { title: name } }\ncommands: { pods: list-pods }\nselects: { pod: a/pod }".to_owned(),
            "6: Flab doesn't know which field has the id of what a row stands for. Say it in `show`, for example `show: { list: { title: name, id: name } }`.",
        ),
        (
            "query: { from: pods, since: 7d }\nshow: { list: { title: name } }\ncommands: { pods: list-pods }".to_owned(),
            "3: Flab doesn't know which time `since` means in what a command prints. Remove `since`, and let the command print only what is new enough.",
        ),
    ] {
        assert_eq!(problem(&text), expected, "{text}");
    }
}

#[test]
fn a_group_can_be_selected_if_it_is_a_thing() {
    let by = |group: &str, kind: &str| {
        parse(&format!(
            "kind: tool\ntitle: x\nselects: {{ it: {kind} }}\nquery: {{ from: flab/run, group: {group} }}\nshow: bars"
        ))
    };
    assert!(by("product", "flab/product").is_ok());
    assert!(by("work", "flab/work").is_ok());
    assert!(by("product", "flab/run").is_err());
}

#[test]
fn a_panel_has_no_code() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("extension.yaml"), COST).unwrap();
    assert!(Tool::load(dir.path()).is_ok());
    fs::write(dir.path().join("main.ts"), "").unwrap();
    let problems = Tool::load(dir.path()).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert_eq!(
        (problems[0].line, problems[0].message.as_str()),
        (
            Some(4),
            "This is a panel, but the folder also has a `main.ts`."
        )
    );
}

#[test]
fn a_page_asks_in_the_same_way() {
    let query = Query::from_json(json!({
        "from": "flab/run",
        "where": {"product": "{odd}", "state": ["failed"]},
        "group": {"started": "day"},
        "measure": {"sum": "cost"},
        "limit": 5,
    }));
    let query = query.unwrap();
    // A page has filled in its inputs, so this is only a strange name.
    assert_eq!(query.only["product"], ["{odd}"]);
    assert_eq!(query.limit, Some(5));
    assert_eq!(
        Query::from_json(json!({"from": "flab/run", "group": "factroy"})).unwrap_err(),
        "A `flab/run` has no field `factroy`. Did you mean `factory`?"
    );
    assert!(Query::from_json(json!("flab/run")).is_err());
    // A command is the page's own business.
    assert!(Query::from_json(json!({"from": "pods"})).is_err());
}

#[test]
fn a_panel_can_ask_for_the_facts_of_tickets() {
    let show = show_of(
        "reads: [flab/work]\nquery:\n  from: flab/ticket\n  where: { type: issue, from: [outside, bot], answered: no, \
         last_from: [you, team], checks: failed, draft: true, asks_me: false, work: open, \
         waiting_for: close, author: kim }\n  sort: unanswered_since\n\
         show: { list: { note: unanswered_since, format: age } }",
    );
    assert_eq!(show["list"]["format"], "age");
    let list = "query: { from: flab/ticket, where: ";
    for (wanted, expected) in [
        (
            "{ checks: red }",
            "The `checks` of a `flab/ticket` is never `red`.",
        ),
        (
            "{ draft: yes }",
            "The `draft` of a `flab/ticket` is never `yes`.",
        ),
        (
            "{ answered: false }",
            "The `answered` of a `flab/ticket` is never `false`.",
        ),
        (
            "{ last_from: bot }",
            "The `last_from` of a `flab/ticket` is never `bot`.",
        ),
        (
            "{ opened: 2026-12-24 }",
            "`opened` is a time, so it doesn't work in `where`",
        ),
    ] {
        let said = problem(&format!("{list}{wanted} }}\nshow: list"));
        assert!(said.contains(expected), "{said}");
    }
    // A list of words can't make columns.
    let said = problem("query: { from: flab/ticket }\nshow: { board: { columns: checks } }");
    assert!(said.contains("`checks` is a list"), "{said}");
}

#[test]
fn a_panel_says_that_it_reads_work_items_before_it_has_what_is_noted_there() {
    for (rest, line) in [
        (
            "query: { from: flab/ticket, where: { waiting_for: close } }\nshow: list",
            3,
        ),
        (
            "query: { from: flab/ticket, where: { work: open } }\nshow: list",
            3,
        ),
        (
            "query: { from: flab/ticket, sort: -look_again }\nshow: list",
            3,
        ),
        (
            "query: { from: flab/ticket }\nshow: { list: { note: next_step } }",
            4,
        ),
        (
            "query: { from: flab/ticket }\nshow: { table: { columns: [title, waiting_for] } }",
            4,
        ),
        (
            "query: { from: flab/ticket }\nshow: { board: { columns: work } }",
            4,
        ),
    ] {
        let said = problem(rest);
        assert!(said.starts_with(&format!("{line}: `")), "{said}");
        assert!(
            said.ends_with("Add the line `reads: [flab/work]`."),
            "{said}"
        );
        let tool = parse(&format!("kind: tool\ntitle: x\nreads: [flab/work]\n{rest}")).unwrap();
        assert_eq!(tool.reads, ["flab/work", "flab/ticket"]);
    }
    // What a ticket's changes have comes from the tracker.
    let rest = "query: { from: flab/ticket, where: { checks: failed, asks_me: true } }\nshow: list";
    assert_eq!(
        parse(&format!("kind: tool\ntitle: x\n{rest}"))
            .unwrap()
            .reads,
        ["flab/ticket"]
    );
    for reads in ["[flab/run]", "[flab/ticket]"] {
        let said = problem(&format!(
            "reads: {reads}\nquery: {{ from: flab/ticket }}\nshow: list"
        ));
        assert!(said.contains("only for a tool with code"), "{said}");
    }
    let said = problem("reads: [flab/work]\nquery: { from: flab/run }\nshow: list");
    assert!(said.contains("only for a tool with code"), "{said}");
}

#[test]
fn a_time_can_be_asked_by_its_age() {
    let tool = parse(
        "kind: tool\ntitle: x\nquery: { from: flab/ticket, where: { last_at: { older_than: 30d } } }\nshow: list",
    )
    .unwrap();
    let json = serde_json::to_value(&tool.panel.unwrap().query).unwrap();
    assert_eq!(json["where"], json!({"last_at": {"older_than": "30d"}}));
    for (wanted, said) in [
        (
            "{ state: { older_than: 30d } }",
            "`state` isn't a time, so it has no age.",
        ),
        (
            "{ last_at: { older_than: soon } }",
            "`soon` isn't a time that Flab can count back.",
        ),
        ("{ last_at: 2026 }", "`last_at` is a time"),
    ] {
        let problems = parse(&format!(
            "kind: tool\ntitle: x\nquery: {{ from: flab/ticket, where: {wanted} }}\nshow: list"
        ))
        .unwrap_err();
        assert!(problems[0].contains(said), "{problems:#?}");
    }
}

#[test]
fn a_board_can_have_lines_of_its_own_and_several_fields_on_a_card() {
    let show = show_of(
        "query: { from: flab/ticket }
show:
  board:
    columns:
      - { title: New, where: { answered: no } }
      - { title: Close?, where: { last_from: [you, team], last_at: { older_than: 30d } } }
      - { title: Rest }
    note: [container, { field: opened, format: age }, changed]",
    );
    assert_eq!(
        show["board"]["columns"],
        json!([
            {"title": "New", "where": {"answered": ["no"]}},
            {"title": "Close?", "where": {"last_at": {"older_than": "30d"}, "last_from": ["you", "team"]}},
            {"title": "Rest"},
        ])
    );
    assert_eq!(
        show["board"]["note"],
        json!([{"field": "container"}, {"field": "opened", "format": "age"}, {"field": "changed", "format": "time"}])
    );
}

#[test]
fn mistakes_in_the_lines_of_a_board() {
    for (show, said) in [
        ("columns: []", "from 1 to 30 lines"),
        ("columns: [{ where: { state: open } }]", "`title`"),
        (
            "columns: [{ title: x, where: { answred: no } }]",
            "Did you mean `answered`?",
        ),
        (
            "columns: [{ title: x, where: { answered: never } }]",
            "is never `never`",
        ),
        ("columns: [{ title: x, whre: {} }]", "`whre`"),
        (
            "columns: [{ title: x, where: { container: \"{repo}\" } }]",
            "can't follow an input",
        ),
        (
            "columns: [{ title: x }], order: [x]",
            "columns from one field",
        ),
        ("note: [autor]", "Did you mean `author`?"),
        ("note: []", "from 1 to 6 fields"),
    ] {
        let problems = parse(&format!(
            "kind: tool\ntitle: x\nquery: {{ from: flab/ticket }}\nshow: {{ board: {{ {show} }} }}"
        ))
        .unwrap_err();
        let all = problems.join(" ");
        assert!(all.contains(said), "{show}: {all}");
    }
}
