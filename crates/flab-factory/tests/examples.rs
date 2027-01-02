//! The examples are valid and are read as intended.

use std::{path::PathBuf, time::Duration};

use flab_factory::{
    FAILED, Factory, ForemanLimits, Limits, Money, Overlap, PASSED, Product, Stage, Target,
    Trigger, Work, check,
};

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn factory(name: &str) -> Factory {
    Factory::load(&examples().join("factories").join(name)).unwrap()
}

fn usd(amount: u64) -> Option<Money> {
    Some(Money {
        micros: amount * 1_000_000,
        currency: "USD".to_owned(),
    })
}

fn to(stage: &str) -> Option<Target> {
    Some(Target::Stage(stage.to_owned()))
}

fn target(stage: &Stage, outcome: &str) -> Option<Target> {
    stage.target(outcome).cloned()
}

#[test]
fn all_examples_are_valid() {
    let report = check(&examples());
    assert_eq!(report.problems, []);
    assert_eq!((report.factories, report.products), (3, 1));
}

#[test]
fn routine() {
    let factory = factory("update-dependencies");
    let [stage] = &factory.stages[..] else {
        panic!("a routine has one stage")
    };
    assert_eq!(factory.start, stage.name);
    assert_eq!(target(stage, PASSED), Some(Target::Done));
    assert_eq!(target(stage, FAILED), to("update"));
}

#[test]
fn process() {
    let factory = factory("feature");
    assert_eq!(
        factory.limits,
        Limits {
            cost: usd(10),
            tokens: None,
            time: Some(Duration::from_secs(2 * 60 * 60)),
            visits: Some(3),
        }
    );
    let names: Vec<_> = factory.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["build", "review", "ship"]);
    assert_eq!(
        factory.stage("build").unwrap().work,
        Work::Worker {
            worker: "builder".to_owned(),
            checks: vec!["test".to_owned(), "lint".to_owned()],
        }
    );
    let ship = factory.stage("ship").unwrap();
    assert_eq!(
        ship.work,
        Work::Ask {
            question: "Accept this change?".to_owned()
        }
    );
    assert_eq!(target(ship, "accept"), Some(Target::Done));
    assert_eq!(target(ship, "reject"), to("build"));
    assert_eq!(target(ship, "other"), None);

    let builder = &factory.workers["builder"];
    assert_eq!(builder.engine, "opencode");
    assert_eq!(builder.model.as_deref(), Some("provider/model"));
    assert_eq!(builder.mode, None);
    assert_eq!(
        builder.prompt,
        "Implement the work item. Add a test that fails without your change."
    );
}

#[test]
fn foreman() {
    let factory = factory("migrate");
    assert_eq!(
        factory.stage("migrate").unwrap().work,
        Work::Foreman {
            foreman: "lead".to_owned(),
            workers: vec!["builder".to_owned(), "reviewer".to_owned()],
            limits: ForemanLimits {
                stage: Limits {
                    cost: usd(20),
                    ..Limits::default()
                },
                workers: Some(6),
                parallel: Some(3),
            },
        }
    );
    assert_eq!(factory.workers["lead"].mode, None);
}

#[test]
fn product() {
    let product = Product::load(&examples().join("products/billing")).unwrap();
    assert_eq!(product.check("test"), Some("just test"));
    assert_eq!(product.factory.unwrap().commit, "4f1c2ab");
    let [event, schedule] = &product.automations[..] else {
        panic!("the example has two automations")
    };
    assert_eq!(event.overlap, Overlap::Queue);
    assert_eq!(
        event.when,
        Trigger::Event {
            event: "github/issue.opened".to_owned(),
            labels: vec!["migration".to_owned()],
        }
    );
    assert_eq!(schedule.overlap, Overlap::Skip);
    assert_eq!(
        schedule.when,
        Trigger::Schedule {
            schedule: "0 6 * * 1".to_owned(),
            timezone: "Europe/Madrid".to_owned(),
        }
    );
    let [elsewhere] = &product.elsewhere[..] else {
        panic!("the example has one automation elsewhere")
    };
    assert_eq!(elsewhere.title, "Update dependencies");
    assert_eq!(elsewhere.branches.as_deref(), Some("deps/"));
}

/// Every example works with OpenCode and with Claude Code. Claude Code has no mode `build`, and
/// without a mode its worker writes, so whoever must not write says `plan`.
#[test]
fn every_example_worker_names_a_mode_that_both_engines_have() {
    for name in ["feature", "migrate", "update-dependencies"] {
        for (worker, settings) in &factory(name).workers {
            let expected = (worker == "reviewer").then_some("plan");
            assert_eq!(settings.mode.as_deref(), expected, "{name}/{worker}");
        }
    }
}

#[test]
fn a_product_says_what_prepares_a_copy_in_its_order_and_for_how_long() {
    let folder = tempfile::tempdir().unwrap();
    let write = |prepare: &str| {
        let text = format!("name: shop\nrepositories: [github.com/acme/shop]\n{prepare}");
        std::fs::write(folder.path().join("product.yaml"), text).unwrap();
        Product::load(folder.path()).unwrap().prepare
    };
    assert_eq!(write(""), None);
    let usual = write("prepare:\n  commands:\n    - pnpm install\n    - just generate\n").unwrap();
    assert_eq!(usual.commands, ["pnpm install", "just generate"]);
    assert_eq!(usual.timeout_seconds, 600);
    let long = write("prepare: { commands: [make], timeout: 1h }\n").unwrap();
    assert_eq!(long.timeout_seconds, 3600);
}
