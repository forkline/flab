//! What a limit question shows next to it: the visit that led to it.

use serde_json::{Value, json};

use crate::bench::{Bench, FACTORY, write};

/// A bench whose factory lets each stage run `visits` times.
fn limited(visits: u64, builder: Value, reviewer: Value) -> Bench {
    let bench = Bench::new(builder, reviewer);
    let factory = FACTORY.replace(
        "start: build",
        &format!("limits: {{ visits: {visits} }}\nstart: build"),
    );
    bench.write("flab/factories/feature/factory.yaml", &factory);
    // The product pins the factory by its commit, so point it at the new one.
    let commit = bench.commit("flab");
    bench.write(
        "flab/products/shop/product.yaml",
        &format!(
            "name: shop\nrepositories: [example.com/shop]\nfactory: feature@{commit}\n\
             checks: {{ test: 'cat answer; grep -q right answer' }}\n"
        ),
    );
    bench
}

/// Starts a run and waits until it asks about a limit. Returns the id and what `flab show` says.
fn waiting(bench: &Bench) -> (String, Value) {
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");
    assert_eq!(
        shown["question"]["about"],
        json!({"limits": ["visits"]}),
        "{shown:#}"
    );
    (run, shown)
}

#[test]
fn the_context_shows_what_a_review_said() {
    // The review sends the work back with a reason, and then build reaches its limit.
    // The question is about build, but what led to it is what the review said.
    let bench = limited(
        1,
        json!([[write("right")]]),
        json!([[{ "say": "The sizes are wrong.\n\nOutcome: changes" }]]),
    );
    let (run, shown) = waiting(&bench);

    assert_eq!(shown["question"]["stage"], "build", "{shown:#}");
    assert_eq!(
        shown["context"],
        json!([{
            "stage": "review",
            "said": { "text": "The sizes are wrong.\n\nOutcome: changes", "shortened": false },
            "failed_checks": [],
        }]),
        "{shown:#}"
    );

    // And the same in words.
    let text = bench.flab(&["show", &run]);
    assert!(text.contains("Last time `review`"), "{text}");
    assert!(text.contains("The sizes are wrong."), "{text}");
}

#[test]
fn the_context_shows_a_failed_check() {
    // The builder writes the wrong answer, the check fails, and build reaches its limit.
    let bench = limited(1, json!([[write("wrong")]]), json!([]));
    let (run, shown) = waiting(&bench);

    assert_eq!(shown["question"]["stage"], "build", "{shown:#}");
    let context = shown["context"].as_array().unwrap();
    assert_eq!(context.len(), 1, "{shown:#}");
    assert_eq!(context[0]["stage"], "build");
    let checks = context[0]["failed_checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{shown:#}");
    assert_eq!(checks[0]["name"], "test");
    assert!(
        checks[0]["output"]["text"]
            .as_str()
            .unwrap()
            .contains("wrong"),
        "{shown:#}"
    );
    assert_eq!(checks[0]["output"]["shortened"], false);
    // A short output has nothing more to point at.
    assert!(checks[0]["output"].get("full_at").is_none(), "{shown:#}");

    let text = bench.flab(&["show", &run]);
    assert!(text.contains("Check `test` failed"), "{text}");
}

#[test]
fn the_context_shows_the_end_of_a_long_check_output_and_where_the_rest_is() {
    // The check prints more than fits: people need its end, and it says where the whole thing is.
    let builder = json!([[{
        "run": "seq 1 1000 > answer; echo wrong >> answer"
    }]]);
    let bench = limited(1, builder, json!([]));
    let (_run, shown) = waiting(&bench);

    assert_eq!(shown["question"]["stage"], "build", "{shown:#}");
    let checks = shown["context"][0]["failed_checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{shown:#}");
    let output = &checks[0]["output"];
    let text = output["text"].as_str().unwrap();
    // The output should show the end (last lines), not the beginning
    assert!(
        text.contains("1000") || text.contains("wrong"),
        "{output:#}"
    );
    assert!(!text.contains("\n1\n"), "{output:#}");
    assert_eq!(output["shortened"], true);
    // The whole output is more than what is shown, so it says where the file is.
    let full_at = output["full_at"].as_str().unwrap();
    assert!(full_at.ends_with("check-test.log"), "{output:#}");
}

#[test]
fn the_context_says_where_a_long_word_from_a_worker_is() {
    // What a worker said keeps its beginning, and says where the whole text is.
    let long = format!("HEAD-MARKER {} TAIL-MARKER", "f".repeat(4000));
    let bench = limited(
        1,
        json!([[write("right")]]),
        json!([[{ "say": format!("{long}\n\nOutcome: changes") }]]),
    );
    let (_run, shown) = waiting(&bench);

    assert_eq!(shown["question"]["stage"], "build", "{shown:#}");
    let said = &shown["context"][0]["said"];
    let text = said["text"].as_str().unwrap();
    assert!(text.starts_with("HEAD-MARKER"), "{said:#}");
    assert!(!text.contains("TAIL-MARKER"), "{said:#}");
    assert_eq!(said["shortened"], true);
    assert_eq!(said["full_at"], json!("events.jsonl"));
}
