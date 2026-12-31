//! Tools that the agent of a conversation makes: what it may read and hand over, what reaches the
//! person, and who keeps one. No model is involved.

use std::fs;

use serde_json::{Value, json};

use crate::agents::{MODERN, call, request, speak, text_of};
use crate::bench::{Bench, id, wait_until};
use crate::edits::Flab;
use crate::tools::{ready, wait_for};

const COST: &str = "# Of all factories\nkind: tool\ntitle: Cost by factory\nquery:\n  from: flab/run\n  \
                    group: factory\n  measure: { sum: cost }\nshow: bars\n";

pub struct Talk {
    pub flab: Flab,
    pub server: Value,
    pub id: String,
}

impl Talk {
    /// Its engine waits, so that its key works until [`Bench::let_go`].
    pub fn begin(files: &[(&str, &str)]) -> Self {
        let bench = Bench::talking(&json!([]));
        let kept = bench.path("server.json");
        bench.change_settings(|settings| {
            let turn = json!([{"keep_server": &kept}, Bench::wait_step()]);
            // One for each conversation.
            let script = json!([turn, turn]);
            settings["engines"]["opencode"][2] = script.to_string().into();
        });
        for (name, text) in files {
            bench.write(&format!("flab/{name}"), text);
        }
        bench.commit("flab");
        let flab = Flab::of(bench);
        let new = json!({"text": "What does each factory cost?", "key": "a"});
        let id = id(&flab.server.post("/api/conversations", &new));
        let server = wait_for_key(&flab.bench);
        Self { flab, server, id }
    }

    /// Another conversation in the same Flab, from here on.
    fn begin_another(&mut self) {
        fs::remove_file(self.flab.bench.path("server.json")).unwrap();
        let new = json!({"text": "And another tool?", "key": "b"});
        self.id = id(&self.flab.server.post("/api/conversations", &new));
        self.server = wait_for_key(&self.flab.bench);
    }

    pub fn call(&self, operation: &str, arguments: Value) -> Result<String, String> {
        let answer = call(&self.flab.bench, &self.server, operation, arguments);
        let text = text_of(&answer).to_owned();
        match answer["result"]["isError"].as_bool() {
            Some(true) => Err(text),
            _ => Ok(text),
        }
    }

    pub fn show(&self, name: &str, text: &str) -> Result<String, String> {
        let files = json!({"extension.yaml": text});
        self.call("show_tool", json!({"name": name, "files": files}))
    }

    pub fn tools(&self) -> Value {
        let path = format!("/api/conversations/{}", self.id);
        self.flab.server.get(&path)["tools"].clone()
    }

    fn of(&self, revision: u64) -> Value {
        json!({"id": self.id, "revision": revision})
    }

    fn take(&self, revision: u64) -> Value {
        json!({"do": "take", "conversation": self.of(revision), "base": null})
    }

    pub fn kept(&self, name: &str) -> String {
        self.flab.read(&format!("flab/tools/{name}/extension.yaml"))
    }

    /// The version of the preview that the person looks at.
    pub fn preview(&self, name: &str, revision: u64) -> Value {
        let look = json!({"conversation": self.of(revision)});
        let path = format!("/api/tools/{name}/preview");
        let (status, preview) = self.flab.page().post(&path, None, &look);
        assert_eq!(status, 200, "{preview}");
        preview["tool"].clone()
    }

    /// Asks for the command `say` as the preview does, or as the tool itself.
    pub fn run(&self, name: &str, preview: Option<&Value>) -> Value {
        let mut body = json!({"values": {}});
        if let Some(preview) = preview {
            body["preview"] = preview["version"].clone();
        }
        self.flab.server.post(&say(name, "run"), &body)
    }

    pub fn allow(&self, name: &str, preview: &Value, asked: &Value, tool: Option<&str>) -> u16 {
        let version = &preview["version"];
        let yes = json!({"content": asked["question"]["content"], "preview": version});
        let page = self.flab.page();
        page.post(&say(name, "allow"), tool, &yes).0
    }
}

fn say(tool: &str, what: &str) -> String {
    format!("/api/tools/{tool}/commands/say/{what}")
}

/// What the engine got to call Flab with.
fn wait_for_key(bench: &Bench) -> Value {
    let kept = bench.path("server.json");
    let read = || serde_json::from_slice::<Value>(&fs::read(&kept).ok()?).ok();
    wait_until("the server", || read().is_some());
    read().unwrap()
}

/// A tool with a command that prints this.
pub fn saying(word: &str) -> String {
    format!(
        "kind: tool\ntitle: Says {word}\ncommands:\n  say: echo {word}\nquery: {{ from: say }}\n\
         show: {{ list: {{ title: name }} }}\n"
    )
}

#[test]
fn the_agent_gets_the_guide_and_can_look_things_up() {
    let mine = "kind: tool\ntitle: Mine\nreads: [flab/run]\n";
    let talk = Talk::begin(&[
        ("tools/mine/extension.yaml", mine),
        ("tools/mine/main.ts", "// Only mine\n"),
    ]);
    let mut guide = String::new();
    let mut offset = 0;
    loop {
        let part = talk.call("tool_guide", json!({"offset": offset})).unwrap();
        let next = part.rsplit_once("To go on, use offset ");
        guide += &part;
        match next.and_then(|(_, rest)| rest.trim_end_matches(".]").parse().ok()) {
            Some(next) => offset = next,
            None => break,
        }
    }
    for part in [
        "`mine` (Mine)",
        "src/model.ts",
        "flab/run.answer",
        "## Three complete tools",
    ] {
        assert!(guide.contains(part), "{part}");
    }
    assert!(!guide.contains("{tools}") && !guide.contains("{library}"));

    let read = |file: &str| talk.call("tool_guide", json!({"read": file}));
    assert!(
        read("library/src/model.ts")
            .unwrap()
            .contains("export interface RunSummary")
    );
    assert_eq!(read("tools/mine/main.ts").unwrap(), "// Only mine\n");
    for file in [
        "library/../../secret",
        "tools/../products/shop/product.yaml",
        "tools/mine/../../flab.yaml",
        "/etc/passwd",
        "products/shop/product.yaml",
        "tools/mine/other.ts",
    ] {
        assert!(read(file).unwrap_err().contains("there is no"), "{file}");
    }
}

#[test]
fn a_tool_that_reads_more_than_it_says_is_not_shown() {
    let talk = Talk::begin(&[]);
    // What a model wrote: it may select runs and answer them, and thought that it may read them.
    let manifest =
        "kind: tool\ntitle: Floor\nselects: { run: flab/run }\nrequests: [flab/run.answer]\n";
    let code = "import { connect } from '@forkline/flab-tool'\n\nconst flab = await connect()\n\
                flab.watch((_, view) => view.query({ from: 'flab/run' }))\n";
    let files = json!({"extension.yaml": manifest, "main.ts": code});
    let said = talk.call("show_tool", json!({"name": "floor", "files": files}));
    let said = said.unwrap_err();
    assert!(said.contains("main.ts:4: This reads `flab/run`"), "{said}");
    assert_eq!(talk.tools(), Value::Null);

    let reads = format!("{manifest}reads: [flab/run]\n");
    talk.show("floor", &reads).unwrap();
}

#[test]
fn only_a_tool_without_mistakes_is_shown_and_only_the_person_keeps_it() {
    let talk = Talk::begin(&[]);
    assert_eq!(talk.tools(), Value::Null);
    let wrong = COST.replace("group:", "grupo:");
    let said = talk.show("cost", &wrong).unwrap_err();
    assert!(said.contains("It isn't shown yet"), "{said}");
    assert!(
        said.contains("extension.yaml:6: ") && said.contains("grupo"),
        "{said}"
    );
    assert!(!said.contains("conversations"), "{said}");
    assert_eq!(talk.tools(), Value::Null);

    // The rest of the file is kept, so a small change is enough.
    let replace = json!([{"file": "extension.yaml", "old": "grupo:", "new": "group:"}]);
    let said = talk.call("show_tool", json!({"name": "cost", "replace": replace}));
    assert!(said.unwrap().contains("“Cost by factory”"));
    let shown = talk.tools();
    assert_eq!(shown[0]["name"], "cost");
    assert_eq!(shown[0]["revision"], 1);
    assert_eq!(shown[0]["new"], true);
    assert!(!talk.flab.bench.path("flab/tools").exists());

    // Nobody but a person on the page looks at it or keeps it.
    let path = "/api/tools/cost/preview";
    let look = json!({"conversation": talk.of(1)});
    let by_program = talk.flab.server.request("POST", path, Some(&look));
    assert_eq!(by_program.0, 403, "{by_program:?}");
    let (status, preview) = talk.flab.page().post(path, None, &look);
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["tool"]["title"], "Cost by factory");
    let by_tool = talk.flab.page().post(path, Some("local/mine"), &look);
    assert_eq!(by_tool.0, 403, "{by_tool:?}");

    let plan = talk.flab.edit("cost", &talk.take(1));
    assert_eq!(plan["files"][0]["path"], "tools/cost/extension.yaml");
    let (message, files) = talk.flab.log().remove(0);
    assert_eq!(message, "Add the tool cost: What does each factory cost?");
    assert_eq!(files, ["tools/cost/extension.yaml"]);
    assert_eq!(talk.tools()[0]["decided"], "kept");
    let record = talk.flab.bench.talk_dir(&talk.id).join("shown.jsonl");
    let record = fs::read_to_string(record).unwrap();
    assert_eq!(record.lines().count(), 2, "{record}");
}

#[test]
fn what_you_keep_is_what_you_looked_at_and_your_own_changes_stay() {
    let talk = Talk::begin(&[]);
    talk.show("cost", COST).unwrap();
    let second = COST.replace("Cost by factory", "Costs");
    talk.show("cost", &second).unwrap();
    let (status, answer) = talk.flab.ask("cost", &talk.take(1), None);
    assert_eq!(status, 409, "{answer}");
    talk.flab.edit("cost", &talk.take(2));

    // It goes on from what you have, and you both changed the one file.
    let mine = talk.kept("cost").replace("title: Costs", "title: My costs");
    talk.flab
        .bench
        .write("flab/tools/cost/extension.yaml", &mine);
    let third = json!([{"file": "extension.yaml", "old": "bars", "new": "table"}]);
    talk.call("show_tool", json!({"name": "cost", "replace": third}))
        .unwrap();
    let shown = talk.tools();
    assert_eq!(
        (
            &shown[0]["revision"],
            &shown[0]["new"],
            &shown[0]["decided"]
        ),
        (&json!(3), &Value::Null, &Value::Null)
    );
    let (_, answer) = talk.flab.ask("cost", &talk.take(3), None);
    assert_eq!(answer["result"], "changed", "{answer}");
    assert_eq!(talk.kept("cost"), mine);

    // Put away, it begins again with yours.
    let path = format!("/api/conversations/{}/put-tool-away", talk.id);
    let which = json!({"tool": "cost", "revision": 3});
    assert_eq!(talk.flab.server.request("POST", &path, Some(&which)).0, 403);
    let (status, after) = talk.flab.page().post(&path, None, &which);
    assert_eq!(status, 200, "{after}");
    assert_eq!(after["tools"][0]["decided"], "put_away");
    talk.show("cost", &mine.replace("bars", "table")).unwrap();
    talk.flab.edit("cost", &talk.take(4));
    assert!(talk.kept("cost").contains("title: My costs"));
}

#[test]
fn what_you_took_back_can_be_kept_again() {
    let talk = Talk::begin(&[]);
    let edit = |edit: &Value| {
        let path = "/api/tools/cost/edit";
        let (status, plan) = talk.flab.page().post(path, None, &json!({"edit": edit}));
        if status != 200 || plan["result"] != "plan" {
            return (status, plan);
        }
        let agreed = json!({"edit": edit, "agree": plan["plan"]["agree"]});
        talk.flab.page().post(path, None, &agreed)
    };
    let back = |revision| json!({"do": "take_back", "conversation": talk.of(revision)});
    talk.show("cost", &saying("one")).unwrap();
    assert_eq!(edit(&back(1)).0, 409);

    let (_, done) = edit(&talk.take(1));
    assert_eq!(done["result"], "done", "{done}");
    let kept = &talk.tools()[0];
    assert_eq!(
        (&kept["decided"], &kept["commit"]),
        (&json!("kept"), &done["commit"])
    );

    // The conversation says so itself, so it does after a reload too.
    let (_, done) = edit(&back(1));
    assert_eq!(done["result"], "done", "{done}");
    assert!(!talk.flab.bench.path("flab/tools/cost").exists());
    let now = &talk.tools()[0];
    assert_eq!(
        (&now["decided"], &now["commit"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(now["new"], true);
    assert_eq!(edit(&back(1)).0, 409);

    // A change is taken back to what there was before it.
    assert_eq!(edit(&talk.take(1)).1["result"], "done");
    talk.show("cost", &saying("two")).unwrap();
    assert_eq!(edit(&talk.take(2)).1["result"], "done");
    assert!(talk.kept("cost").contains("echo two"));
    assert_eq!(edit(&back(2)).1["result"], "done");
    assert!(talk.kept("cost").contains("echo one"));
    assert_eq!(talk.tools()[0]["new"], Value::Null);
    assert_eq!(edit(&talk.take(2)).1["result"], "done");

    // Not any more once something else changed it.
    let before = talk.flab.git(&["rev-parse", "HEAD~1"]);
    let file = "flab/tools/cost/extension.yaml";
    talk.flab.bench.write(file, &saying("mine"));
    talk.flab.git(&["commit", "-aqm", "By hand"]);
    let (status, why) = edit(&back(2));
    assert_eq!(status, 409, "{why}");
    assert!(talk.kept("cost").contains("echo mine"));
    assert_eq!(talk.tools()[0]["decided"], "kept");

    // If it is like before already, there is nothing to undo, and it says so.
    edit(&json!({"do": "go_back", "commit": before}));
    assert!(talk.kept("cost").contains("echo one"));
    assert_eq!(edit(&back(2)).1["result"], "same");
    assert_eq!(talk.tools()[0]["decided"], Value::Null);
}

#[test]
fn one_yes_is_for_the_commands_of_all_tools_that_a_conversation_makes() {
    let mut talk = Talk::begin(&[]);
    talk.show("pods", &saying("one")).unwrap();
    let preview = talk.preview("pods", 1);
    let asked = talk.run("pods", Some(&preview));
    assert_eq!(asked["result"], "asks", "{asked}");
    assert_eq!(asked["question"]["counts_for"], "making");
    assert_eq!(asked["question"]["text"], "echo one");
    // The tool that asks can't say yes, and neither can the agent with its key.
    assert_eq!(
        talk.allow("pods", &preview, &asked, Some("local/pods")),
        403
    );
    let yes = json!({"content": asked["question"]["content"], "preview": preview["version"]});
    let (status, _) = talk
        .flab
        .server
        .request("POST", &say("pods", "allow"), Some(&yes));
    assert_eq!(status, 403);
    assert_eq!(talk.run("pods", Some(&preview))["result"], "asks");
    assert_eq!(talk.allow("pods", &preview, &asked, None), 200);
    assert_eq!(talk.run("pods", Some(&preview))["output"], "one\n");
    assert_eq!(talk.preview("pods", 1)["allowed"], json!(["say"]));

    // What it makes of it runs, and another tool too.
    talk.show("pods", &saying("two")).unwrap();
    let second = talk.preview("pods", 2);
    assert_eq!(talk.run("pods", Some(&second))["output"], "two\n");
    talk.show("nodes", &saying("three")).unwrap();
    let nodes = talk.preview("nodes", 1);
    assert_eq!(talk.run("nodes", Some(&nodes))["output"], "three\n");

    // A tool of these names that didn't come from here still asks, and so does what another
    // conversation makes.
    talk.flab
        .bench
        .write("flab/tools/nodes/extension.yaml", &saying("four"));
    ready(&talk.flab.server, "nodes");
    assert_eq!(talk.run("nodes", None)["result"], "asks");
    talk.begin_another();
    talk.show("pods", &saying("five")).unwrap();
    let other = talk.preview("pods", 1);
    assert_eq!(talk.run("pods", Some(&other))["result"], "asks");
    assert_eq!(talk.run("pods", Some(&second))["output"], "two\n");

    // Taken back, all of it asks again.
    let back = format!(
        "{}?preview={}",
        say("nodes", "withdraw"),
        nodes["version"].as_str().unwrap()
    );
    assert_eq!(talk.flab.page().post(&back, None, &json!({})).0, 200);
    assert_eq!(talk.run("pods", Some(&second))["result"], "asks");
}

#[test]
fn keeping_a_tool_is_the_yes_to_its_commands() {
    let talk = Talk::begin(&[]);
    talk.show("pods", &saying("one")).unwrap();
    // To see what keeping it would do is no yes.
    let (_, plan) = talk.flab.ask("pods", &talk.take(1), None);
    assert_eq!(plan["plan"]["runs"], json!(["echo one"]), "{plan}");
    talk.flab
        .bench
        .write("flab/tools/pods/extension.yaml", &saying("zero"));
    ready(&talk.flab.server, "pods");
    assert_eq!(talk.run("pods", None)["result"], "asks");
    fs::remove_dir_all(talk.flab.bench.path("flab/tools/pods")).unwrap();

    talk.flab.edit("pods", &talk.take(1));
    let kept = wait_for(&talk.flab.server, "pods", "the kept tool", |tool| {
        tool["title"] == "Says one" && tool["version"].is_string()
    });
    assert_eq!(kept["allowed"], json!(["say"]));
    assert_eq!(talk.run("pods", None)["output"], "one\n");

    // The agent shows a tool without asking anybody. So the yes to what the person has isn't one to
    // what the agent makes of it.
    talk.show("pods", &saying("two")).unwrap();
    let preview = talk.preview("pods", 2);
    assert_eq!(talk.run("pods", Some(&preview))["result"], "asks");

    // Another tool of the same name, after this one was removed, asks for itself.
    talk.flab.edit("pods", &json!({"do": "remove"}));
    talk.flab
        .bench
        .write("flab/tools/pods/extension.yaml", &saying("three"));
    wait_for(&talk.flab.server, "pods", "the other tool", |tool| {
        tool["title"] == "Says three" && tool["version"].is_string()
    });
    assert_eq!(talk.run("pods", None)["result"], "asks");
}

#[test]
fn the_plan_is_shown_again_when_the_commands_are_others_by_then() {
    const PLACE: &str = "flab/tools/pods";
    let about = |commands: &str| format!("kind: tool\ntitle: Pods\ncommands:\n{commands}");
    let one = about("  say: echo one\n");
    let two = about("  say: echo one\n  more: echo two\n");
    let three = about("  say: echo one\n  more: echo two\n  last: echo three\n");
    let talk = Talk::begin(&[
        ("tools/pods/extension.yaml", &one),
        ("tools/pods/main.ts", "document.title = 'Pods'\n"),
    ]);
    let server = &talk.flab.server;
    ready(server, "pods");
    let has = |command: &str| {
        wait_for(server, "pods", command, |tool| {
            tool["commands"][command].is_string()
        })
    };
    // The agent changes only the code.
    let replace = json!([{"file": "main.ts", "old": "'Pods'", "new": "'My pods'"}]);
    talk.call("show_tool", json!({"name": "pods", "replace": replace}))
        .unwrap();
    let (_, seen) = talk.flab.ask("pods", &talk.take(1), None);
    let seen = &seen["plan"];
    assert_eq!(seen["runs"], json!(["echo one"]), "{seen}");
    assert_eq!(seen["files"].as_array().unwrap().len(), 1, "{seen}");

    talk.flab
        .bench
        .write(&format!("{PLACE}/extension.yaml"), &two);
    let (_, again) = talk.flab.ask("pods", &talk.take(1), Some(&seen["agree"]));
    assert_eq!(again["result"], "plan", "{again}");
    let again = &again["plan"];
    assert_eq!(again["runs"], json!(["echo one", "echo two"]), "{again}");
    let code = format!("{PLACE}/main.ts");
    assert!(!talk.flab.read(&code).contains("My pods"));
    assert_eq!(has("more")["allowed"], json!([]));

    // The same if the code is there already, so that there is nothing left to write.
    talk.flab
        .bench
        .write(&format!("{PLACE}/extension.yaml"), &three);
    talk.flab.bench.write(&code, "document.title = 'My pods'\n");
    let (_, same) = talk.flab.ask("pods", &talk.take(1), Some(&again["agree"]));
    assert_eq!(same["result"], "same", "{same}");
    assert_eq!(has("last")["allowed"], json!([]));
    assert_eq!(talk.run("pods", None)["result"], "asks");
}

#[test]
fn an_agent_cant_hand_over_what_isnt_a_tool() {
    let talk = Talk::begin(&[]);
    let show = |arguments: Value| talk.call("show_tool", arguments).unwrap_err();
    for name in ["../cost", "", ".git"] {
        let files = json!({"extension.yaml": COST});
        show(json!({"name": name, "files": files}));
    }
    for file in ["../../x", ".git/hooks/pre-commit", "/etc/x", "a//b"] {
        let said = show(json!({"name": "cost", "files": {file: "x", "extension.yaml": COST}}));
        assert!(said.contains("isn't a path in a tool"), "{said}");
    }
    let said = show(json!({"name": "cost", "files": {"main.ts": "x"}}));
    assert!(said.contains("needs an extension.yaml"), "{said}");
    let large = "x".repeat(1_000_001);
    let said = show(json!({"name": "cost", "files": {"extension.yaml": COST, "x.ts": large}}));
    assert!(said.contains("at most"), "{said}");
    let old = json!([{"file": "extension.yaml", "old": "o", "new": "x"}]);
    let said = show(json!({"name": "cost", "files": {"extension.yaml": COST}, "replace": old}));
    assert!(said.contains("nothing was changed"), "{said}");
    assert_eq!(talk.tools(), Value::Null);
    let operations = talk.flab.bench.talk_dir(&talk.id).join("operations.jsonl");
    let operations = fs::read_to_string(operations).unwrap();
    assert_eq!(operations.lines().count(), 10, "{operations}");
    assert!(operations.lines().all(|line| line.contains("refused")));

    // With the end of the engine, its key does nothing more.
    talk.flab.bench.let_go();
    wait_until("the end of the engine", || {
        talk.flab.bench.flab_json(&["show", &talk.id])["runner"] == false
    });
    assert!(talk.show("cost", COST).unwrap_err().contains("this key"));
}

/// Also for calls that fail, as an agent could go on with one mistake for ever.
#[test]
fn an_agent_that_cant_repair_its_tool_comes_to_an_end() {
    let talk = Talk::begin(&[]);
    talk.show("cost", COST).unwrap();
    assert!(talk.show("cost", "kind: tool\n").is_err());
    let file = talk.flab.bench.talk_dir(&talk.id).join("operations.jsonl");
    let done = fs::read_to_string(&file).unwrap();
    let failed = done.lines().last().unwrap();
    assert!(failed.contains("refused"), "{failed}");
    fs::write(&file, format!("{done}{}", format!("{failed}\n").repeat(57))).unwrap();
    talk.show("cost", COST).unwrap();
    let said = talk.show("cost", COST).unwrap_err();
    assert!(said.contains("60 times in an hour"), "{said}");
    // What the person has to look at stays.
    assert_eq!(talk.tools()[0]["revision"], 2);
}

/// What the engine of a conversation is told at the start, and what it may call.
fn offered(bench: &Bench, server: &Value) -> (String, Value) {
    let ask = |method: &str| request(method, json!({}), MODERN);
    let answers = speak(bench, server, &[ask("server/discover"), ask("tools/list")]);
    let told = answers[0]["result"]["instructions"].as_str().unwrap();
    (told.to_owned(), answers[1]["result"]["tools"].clone())
}

#[test]
fn a_conversation_that_makes_a_tool_says_so_and_may_do_nothing_more() {
    let usual = Talk::begin(&[("tools/mine/extension.yaml", COST)]);
    let (flab, bench) = (&usual.flab, &usual.flab.bench);
    let kept = bench.path("maker-server.json");
    bench.change_settings(|settings| {
        let script = json!([[{"keep_server": &kept}, Bench::wait_step()]]);
        let mut engine = settings["engines"]["opencode"].clone();
        engine[1] = json!(bench.path("maker.json"));
        engine[2] = script.to_string().into();
        settings["engines"]["maker"] = engine;
        settings["tool_maker"] = json!({"engine": "maker", "model": "a/b"});
    });
    let begin = |new: &Value| flab.page().post("/api/conversations", None, new);
    let new = |makes: Value, key: &str| json!({"text": "By week", "key": key, "makes": makes});

    // Only a person begins one, and its folder is no path to another place.
    let (status, answer) = flab.page().post(
        "/api/conversations",
        Some("acme/evil"),
        &new(json!({}), "b"),
    );
    assert_eq!(status, 403, "{answer}");
    for tool in ["../mine", "", "a/b"] {
        let (status, answer) = begin(&new(json!({"tool": tool}), "b"));
        assert_eq!(status, 400, "{tool:?}: {answer}");
    }
    let (status, making) = begin(&new(json!({"tool": "mine"}), "b"));
    assert_eq!(status, 200, "{making}");
    assert_eq!(making["makes"], json!({"tool": "mine"}));
    assert_eq!(
        (&making["engine"], &making["model"]),
        (&json!("maker"), &json!("a/b"))
    );
    assert_eq!(making["place"]["type"], "empty");
    let own = id(&making);
    // Asking again is the same one, but not for something else.
    let (_, again) = begin(&new(json!({"tool": "mine"}), "b"));
    assert_eq!(id(&again), own);
    let (status, answer) = begin(&new(json!({}), "b"));
    assert_eq!(status, 409, "{answer}");
    // Nobody changes it afterwards, also no person.
    let change = json!({"makes": {}, "title": "x"});
    let path = format!("/api/conversations/{}/change", usual.id);
    let (status, answer) = flab.page().post(&path, None, &change);
    assert!(matches!(status, 400 | 422), "{status} {answer}");

    let listed = |query: &str| -> Vec<String> {
        let list = flab.server.get(&format!("/api/conversations{query}"));
        let list = list["conversations"].as_array().unwrap().iter();
        list.map(id).collect()
    };
    assert_eq!(listed("?makes=true"), [own.as_str()]);
    assert_eq!(listed("?makes=false"), [usual.id.as_str()]);
    assert_eq!(listed("").len(), 2);

    let read = || serde_json::from_slice::<Value>(&fs::read(&kept).ok()?).ok();
    wait_until("the server", || read().is_some());
    let server = read().unwrap();
    let (told, operations) = offered(bench, &server);
    let (told_usually, usual_operations) = offered(bench, &usual.server);
    assert!(
        told.starts_with("The person began this conversation in Flab to change their tool `mine`"),
        "{told}"
    );
    // The rest is the same, without what tells a tool from an answer.
    let (_, last) = told_usually.split_once("Only the person can ask").unwrap();
    assert!(told.ends_with(last), "{told}");
    assert!(told_usually.contains("in an answer"), "{told_usually}");
    assert!(!told.contains("in an answer"), "{told}");
    assert_eq!(operations, usual_operations);

    // The list says what it made, so a page needs no look at each one.
    let files = json!({"extension.yaml": COST.replace("Cost by factory", "Cost by week")});
    let show = json!({"name": "mine", "files": files});
    let shown = call(bench, &server, "show_tool", show);
    assert!(text_of(&shown).contains("beside this conversation"));
    let list = flab.server.get("/api/conversations?makes=true");
    let tool = &list["conversations"][0]["tools"][0];
    assert_eq!(
        (&tool["name"], &tool["title"], &tool["revision"]),
        (&json!("mine"), &json!("Cost by week"), &json!(1))
    );
    // It is a preview like any other: the file of the person is as before.
    assert_eq!(usual.kept("mine"), COST);
    bench.let_go();
}

#[test]
fn a_tool_goes_along_on_a_card() {
    let talk = Talk::begin(&[
        ("tools/mine/extension.yaml", COST),
        ("tools/mine/notes.md", "Only mine\n"),
    ]);
    let card = |id: &str| {
        let thing = json!({"connection": "local", "kind": "flab/tool", "id": id});
        let things = json!({"things": [thing]});
        talk.flab.server.post("/api/along", &things)
    };
    let shown = card("mine");
    assert_eq!(shown["left_out"], json!([]));
    assert_eq!(shown["cards"][0]["title"], "Tool: Cost by factory");
    assert_eq!(
        shown["cards"][0]["text"],
        format!("Folder: tools/mine\nFiles: extension.yaml, notes.md\n\nextension.yaml:\n{COST}")
    );
    for id in ["other", "../products", ""] {
        let shown = card(id);
        assert_eq!(shown["cards"], json!([]), "{id:?}");
        assert_eq!(shown["left_out"].as_array().unwrap().len(), 1, "{id:?}");
    }
    talk.flab.bench.let_go();
}
