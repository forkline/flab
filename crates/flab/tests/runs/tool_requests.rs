//! Asking an agent for a tool: what it gets, what comes back, and who may do that. The agent follows a
//! script, so no model is involved.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::bench::{Bench, id};
use crate::edits::Flab;
use crate::tools::{ready, serve};

/// "Cost by factory", as an agent could write it: right, and not as the form writes it.
const BY_AN_AGENT: &str = "title: \"Cost by factory\"
kind: tool
show: bars
query: { measure: { sum: cost }, group: factory, where: { product: '{product}' }, from: flab/run }
inputs:
  product: flab/product
";

/// Writes a file with a command, as an agent does.
fn writes(file: &str, text: &str) -> Value {
    let folder = Path::new(file).parent().unwrap().display();
    json!({"run": format!("mkdir -p {folder} && cat > {file} <<'END'\n{text}END")})
}

/// Someone whose agent for tools follows this script, a list of turns.
fn with_maker(turns: &Value) -> Bench {
    let bench = Bench::simple();
    bench.commit("flab");
    let file = bench.data().join("settings.json");
    let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let engine = settings["engines"]["builder"][0].clone();
    let session = bench.path("maker.json");
    settings["engines"]["maker"] = json!([engine, session, turns.to_string()]);
    settings["tool_maker"] = json!({"engine": "maker"});
    bench.settings(&settings);
    bench
}

fn request(flab: &Flab, text: &str, tool: Option<&str>) -> String {
    let body = json!({"text": text, "tool": tool});
    let (status, run) = flab.page().post("/api/tool-requests", None, &body);
    assert_eq!(status, 200, "{run}");
    id(&run)
}

/// Asks for a tool and waits until the agent is done.
fn asked(flab: &Flab, text: &str, tool: Option<&str>) -> String {
    let run = request(flab, text, tool);
    let shown = flab.bench.wait_for(&run, "waiting");
    assert_eq!(shown["question"]["stage"], "look", "{shown:#}");
    run
}

fn take(run: &str, base: &Value) -> Value {
    json!({"do": "take", "run": run, "base": base})
}

fn preview(flab: &Flab, tool: &str, run: &str) -> (u16, Value) {
    let path = format!("/api/tools/{tool}/preview");
    flab.page().post(&path, None, &json!({"run": run}))
}

#[test]
fn the_form_and_an_agent_make_the_same_file() {
    let bench = with_maker(&json!([[
        // What it needs is there, and nothing else of the person.
        {"run": "test -s GUIDE.md && test -s library/src/index.ts && test -s others/mine/extension.yaml"},
        {"run": "ls > $HOME/seen; ls -A others/mine >> $HOME/seen"},
        writes("tools/new-tool/extension.yaml", BY_AN_AGENT),
        {"say": "It shows what each factory cost."}
    ]]));
    bench.write(
        "flab/tools/mine/extension.yaml",
        "kind: tool\ntitle: Mine\nreads: [flab/run]\n",
    );
    bench.write("flab/tools/mine/main.ts", "// Only mine\n");
    bench.commit("flab");
    let flab = Flab::of(bench);
    let run = asked(&flab, "Cost by factory, please\nFor one product", None);
    let seen = flab.read("home/seen");
    assert_eq!(seen, "GUIDE.md\nlibrary\nothers\nextension.yaml\n");

    // It's a run like any other, but neither about a product nor work of the person.
    let shown = flab.bench.flab_json(&["show", &run]);
    assert_eq!(shown["tool"], json!({"name": "new-tool", "new": true}));
    assert_eq!(shown["title"], "Cost by factory, please");
    assert_eq!(
        (&shown["product"], &shown["work"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(
        shown["visits"][0]["evidence"][2]["name"], "flab-check",
        "{shown:#}"
    );
    assert_eq!(flab.server.get("/api/work")["work"], json!([]));

    let (status, seen) = preview(&flab, "cost", &run);
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["mistakes"], json!([]));
    assert_eq!(seen["tool"]["title"], "Cost by factory");
    assert!(!flab.bench.path("flab/tools/cost").exists());

    let plan = flab.edit("cost", &take(&run, &Value::Null));
    assert_eq!(plan["lost"], json!([]));
    let by_agent = flab.read("flab/tools/cost/extension.yaml");
    let (message, files) = flab.log().remove(0);
    assert_eq!(message, "Add the tool cost: Cost by factory, please");
    assert_eq!(files, ["tools/cost/extension.yaml"]);

    let form = json!({
        "kind": "tool",
        "title": "Cost by factory",
        "inputs": {"product": "flab/product"},
        "query": {
            "from": "flab/run",
            "where": {"product": "{product}"},
            "group": "factory",
            "measure": {"sum": "cost"}
        },
        "show": "bars"
    });
    flab.edit(
        "by-hand",
        &json!({"do": "save", "draft": form, "base": null}),
    );
    assert_eq!(by_agent, flab.read("flab/tools/by-hand/extension.yaml"));

    // Taking it again changes nothing, and an answer ends the run.
    let again = flab.ask("cost", &take(&run, &Value::Null), None).1;
    assert_eq!(again, json!({"result": "same"}));
    flab.bench.flab(&["answer", &run, "finished"]);
    flab.bench.wait_for(&run, "succeeded");
}

#[test]
fn an_agent_repairs_what_the_check_finds_and_then_what_the_person_says() {
    let file = "tools/new-tool/extension.yaml";
    let flab = Flab::of(with_maker(&json!([
        [writes(file, &BY_AN_AGENT.replace("bars", "bar"))],
        [writes(file, BY_AN_AGENT)],
        [writes(file, &BY_AN_AGENT.replace("bars", "table"))],
    ])));
    let run = asked(&flab, "What each factory cost", None);
    let shown = flab.bench.flab_json(&["show", &run]);
    let visits = shown["visits"].as_array().unwrap().iter();
    let outcomes: Vec<_> = visits.map(|visit| visit["outcome"].clone()).collect();
    assert_eq!(
        outcomes[..2],
        [json!("failed"), json!("passed")],
        "{shown:#}"
    );

    flab.bench
        .flab(&["answer", &run, "change", "--message", "As a table"]);
    flab.bench.wait_for(&run, "waiting");
    let (_, seen) = preview(&flab, "cost", &run);
    assert_eq!(seen["mistakes"], json!([]), "{seen}");
    flab.edit("cost", &take(&run, &Value::Null));
    assert!(
        flab.read("flab/tools/cost/extension.yaml")
            .ends_with("show: table\n")
    );

    // Throwing it away stays possible after that, and takes nothing back.
    flab.bench.flab(&["cancel", &run]);
    flab.bench.wait_for(&run, "cancelled");
    assert!(flab.bench.path("flab/tools/cost").exists());
}

const NOTES: &str = "kind: tool\ntitle: Notes\nreads: [flab/run]\n";

/// A tool with code, and an agent that changes both files of it.
fn with_notes() -> Bench {
    let bench = with_maker(&json!([[
        writes(
            "tools/notes/extension.yaml",
            &NOTES.replace("Notes", "By the agent")
        ),
        writes("tools/notes/more.ts", "export const more = 1\n"),
    ]]));
    bench.write("flab/tools/notes/extension.yaml", NOTES);
    bench.write("flab/tools/notes/main.ts", "document.title = 'one'\n");
    bench.commit("flab");
    bench
}

#[test]
fn what_you_changed_meanwhile_stays() {
    let flab = Flab::of(with_notes());
    let run = asked(&flab, "Another title", Some("notes"));
    flab.bench
        .write("flab/tools/notes/main.ts", "document.title = 'two'\n");

    // Different files go together, and yours isn't even committed by this.
    let plan = flab.edit("notes", &take(&run, &Value::Null));
    assert_eq!(plan["first"], json!([]));
    assert_eq!(
        flab.read("flab/tools/notes/main.ts"),
        "document.title = 'two'\n"
    );
    assert!(
        flab.read("flab/tools/notes/extension.yaml")
            .contains("By the agent")
    );
    assert!(flab.bench.path("flab/tools/notes/more.ts").exists());
    let (message, files) = flab.log().remove(0);
    assert_eq!(message, "Change the tool notes: Another title");
    assert_eq!(files, ["tools/notes/extension.yaml", "tools/notes/more.ts"]);
}

#[test]
fn what_both_changed_is_never_overwritten_without_a_yes() {
    let flab = Flab::of(with_notes());
    let run = asked(&flab, "Another title", Some("notes"));
    let mine = NOTES.replace("Notes", "By hand");
    flab.bench.write("flab/tools/notes/extension.yaml", &mine);

    let (_, answer) = flab.ask("notes", &take(&run, &Value::Null), None);
    assert_eq!(answer["result"], "changed", "{answer}");
    let diff = answer["diff"].as_str().unwrap();
    assert!(diff.contains("-title: By hand") && diff.contains("+title: By the agent"));
    assert!(!diff.contains("more.ts"), "{diff}");
    assert_eq!(flab.read("flab/tools/notes/extension.yaml"), mine);

    // The yes is only for what was shown.
    let edit = take(&run, &answer["base"]);
    flab.bench.write(
        "flab/tools/notes/extension.yaml",
        &mine.replace("hand", "me"),
    );
    let (_, again) = flab.ask("notes", &edit, None);
    assert_eq!(again["result"], "changed", "{again}");
    flab.edit("notes", &take(&run, &again["base"]));
    assert!(
        flab.read("flab/tools/notes/extension.yaml")
            .contains("By the agent")
    );
    let kept = flab.git(&["show", "HEAD~1:tools/notes/extension.yaml"]);
    assert!(kept.contains("By me"));
}

#[test]
fn a_new_tool_never_takes_the_place_of_another_one_by_itself() {
    let turn = [writes("tools/new-tool/extension.yaml", BY_AN_AGENT)];
    let bench = with_maker(&json!([turn]));
    bench.write("flab/tools/cost/extension.yaml", NOTES);
    bench.write("flab/tools/cost/main.ts", "document.title = 'one'\n");
    bench.commit("flab");
    let flab = Flab::of(bench);
    let run = asked(&flab, "Cost", None);
    let (_, answer) = flab.ask("cost", &take(&run, &Value::Null), None);
    assert_eq!(answer["result"], "changed", "{answer}");
    assert!(
        flab.read("flab/tools/cost/extension.yaml")
            .contains("Notes")
    );
}

#[test]
fn only_the_signed_in_page_itself_may_ask_and_keep() {
    let turn = [writes("tools/new-tool/extension.yaml", BY_AN_AGENT)];
    let flab = Flab::of(with_maker(&json!([turn])));
    let run = asked(&flab, "Cost", None);
    for (path, body) in [
        ("/api/tool-requests", json!({"text": "Another one"})),
        ("/api/tools/cost/preview", json!({"run": run})),
        (
            "/api/tools/cost/edit",
            json!({"edit": take(&run, &Value::Null)}),
        ),
    ] {
        let token = flab.server.request("POST", path, Some(&body));
        let tool = flab.page().post(path, Some("local/cost"), &body);
        for (status, answer) in [token, tool] {
            assert_eq!(status, 403, "{path}: {answer}");
        }
    }
    let runs = flab.server.get("/api/runs");
    assert_eq!(runs["runs"].as_array().unwrap().len(), 1);
}

#[test]
fn what_is_no_tool_never_gets_out_of_the_working_copy() {
    let file = "tools/new-tool/extension.yaml";
    let bench = with_maker(&json!([
        [
            writes(file, NOTES),
            {"run": "echo 'document.title = 1' > tools/new-tool/main.ts"},
            {"run": "ln -s /etc/hostname tools/new-tool/link"}
        ],
        [
            {"run": "rm tools/new-tool/link"},
            {"run": "for n in $(seq 600); do echo > tools/new-tool/$n.txt; done"}
        ],
    ]));
    let flab = Flab::of(bench);
    let run = asked(&flab, "Something odd", None);
    for (tool, hint) in [("odd", "link"), ("../odd", "")] {
        let (status, answer) = preview(&flab, tool, &run);
        assert_ne!(status, 200, "{answer}");
        assert!(answer["error"].as_str().unwrap_or_default().contains(hint));
    }
    let (status, answer) = flab.ask("odd", &take(&run, &Value::Null), None);
    assert_ne!(status, 200, "{answer}");
    flab.bench.flab(&["answer", &run, "change"]);
    flab.bench.wait_for(&run, "waiting");
    let (status, answer) = flab.ask("odd", &take(&run, &Value::Null), None);
    assert_ne!(status, 200);
    assert!(answer["error"].as_str().unwrap().contains("500 files"));
    assert!(!flab.bench.path("flab/tools").exists());
}

#[test]
fn a_run_is_only_about_its_own_tool() {
    let flab = Flab::of(with_notes());
    flab.bench.write("flab/tools/other/extension.yaml", NOTES);
    flab.bench
        .write("flab/tools/other/main.ts", "document.title = 'x'\n");
    flab.bench.commit("flab");
    let run = asked(&flab, "Another title", Some("notes"));
    let (status, answer) = flab.ask("other", &take(&run, &Value::Null), None);
    assert_eq!(status, 400, "{answer}");
    assert_eq!(preview(&flab, "other", &run).0, 400);

    // And a run about a product has no tool.
    let other = flab.bench.start();
    flab.bench.wait_for(&other, "waiting");
    assert_eq!(preview(&flab, "notes", &other).0, 400);
}

#[test]
fn a_request_that_cannot_start_says_why_and_leaves_nothing() {
    let flab = Flab::of(with_maker(&json!([])));
    let ask = |body: &Value| flab.page().post("/api/tool-requests", None, body);
    let mut refused = Vec::new();
    refused.push(ask(&json!({"text": " \n"})));
    refused.push(ask(&json!({"text": "Change it", "tool": "nothing"})));
    refused.push(ask(&json!({"text": "Change it", "tool": "../x"})));
    let file = flab.bench.data().join("settings.json");
    let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    settings["tool_maker"]["engine"] = json!("nobody");
    flab.bench.settings(&settings);
    refused.push(ask(&json!({"text": "A tool"})));
    for (status, answer) in &refused {
        assert!([400, 404].contains(status), "{answer}");
    }
    assert!(refused[3].1["error"].as_str().unwrap().contains("nobody"));
    let left = fs::read_dir(flab.bench.data().join("asked"));
    assert_eq!(left.map_or(0, Iterator::count), 0);
    assert_eq!(flab.server.get("/api/runs")["runs"], json!([]));
}

#[test]
fn the_same_request_starts_only_once() {
    let turn = [writes("tools/new-tool/extension.yaml", BY_AN_AGENT)];
    let flab = Flab::of(with_maker(&json!([turn])));
    let ask = |text: &str| {
        let body = json!({"text": text, "key": "k1"});
        flab.page().post("/api/tool-requests", None, &body)
    };
    let first = id(&ask("Cost").1);
    assert_eq!(id(&ask("Cost").1), first);
    assert_eq!(ask("Something else").0, 409);
    flab.bench.wait_for(&first, "waiting");
    let kept = fs::read_dir(flab.bench.data().join("asked")).unwrap();
    assert_eq!(kept.count(), 1);
}

#[test]
fn a_tool_makes_and_changes_work_items_only_if_it_says_so() {
    let bench = Bench::simple();
    let asks = NOTES.replace(
        "reads",
        "requests: [flab/work.create, flab/work.change, flab/work.close, flab/work.reopen]\nreads",
    );
    for (name, text) in [("may", asks.as_str()), ("mayn-t", NOTES)] {
        bench.write(&format!("flab/tools/{name}/extension.yaml"), text);
        bench.write(
            &format!("flab/tools/{name}/main.ts"),
            "document.title = 'x'\n",
        );
    }
    let server = serve(&bench);
    ready(&server, "may");
    ready(&server, "mayn-t");
    let page = crate::asked::Page::open(&bench, &server);
    let new = json!({"text": "Look at the pods"});
    let (status, answer) = page.post("/api/work", Some("local/mayn-t"), &new);
    assert_eq!(status, 403, "{answer}");
    let (status, work) = page.post("/api/work", Some("local/may"), &new);
    assert_eq!(status, 200, "{work}");
    assert_eq!(work["created_by"]["claimed_name"], "local/may");

    let path = |what: &str| format!("/api/work/{}/{what}", id(&work));
    let change = json!({"revision": 1, "next_step": "Restart them"});
    for (what, body) in [
        ("change", &change),
        ("close", &json!({})),
        ("reopen", &json!({})),
    ] {
        let (status, answer) = page.post(&path(what), Some("local/mayn-t"), body);
        assert_eq!(status, 403, "{answer}");
        let (status, work) = page.post(&path(what), Some("local/may"), body);
        assert_eq!(status, 200, "{work}");
        assert_eq!(work["changed_by"]["claimed_name"], "local/may");
    }
}

#[test]
fn a_tool_is_made_with_the_model_that_is_chosen_or_the_usual_one_of_the_engine() {
    let turn = [writes("tools/new-tool/extension.yaml", BY_AN_AGENT)];
    let bench = with_maker(&json!([turn, turn, turn]));
    bench.change_settings(|settings| {
        settings["tool_maker"]["model"] = json!("older/model");
        settings["models"] = json!({"builder": "of/builder"});
    });
    let flab = Flab::of(bench);
    let maker = |flab: &Flab| flab.page().get("/api/tool-maker", None).1;
    assert_eq!(
        maker(&flab),
        json!({"engine": "maker", "model": "older/model"})
    );

    // The model that the run of a request is made with.
    let model = |body: Value| {
        let (status, run) = flab.page().post("/api/tool-requests", None, &body);
        assert_eq!(status, 200, "{run}");
        let id = id(&run);
        flab.bench.wait_for(&id, "waiting");
        let file = flab.bench.run_dir(&id).join("run.json");
        let request: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        request.to_string()
    };
    let used = model(json!({"text": "One", "model": "chosen/model"}));
    assert!(
        used.contains("chosen/model") && !used.contains("older/model"),
        "{used}"
    );
    // Another engine has its own, and never the maker's.
    let used = model(json!({"text": "Two", "engine": "builder"}));
    assert!(
        used.contains("of/builder") && !used.contains("older/model"),
        "{used}"
    );

    flab.bench
        .change_settings(|settings| settings["models"]["maker"] = json!("usual/model"));
    assert_eq!(
        maker(&flab),
        json!({"engine": "maker", "model": "usual/model"})
    );
}
