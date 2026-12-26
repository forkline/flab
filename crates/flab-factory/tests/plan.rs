//! The plan of a factory, also of one with mistakes, and the checker for a text that isn't saved.

use std::fs;
use std::path::Path;

use flab_factory::{
    Does, PlanRoute, PlanStage, check, check_factory_text, parse_limits, read_plan,
};

const FEATURE: &str = "\
name: feature
limits: { cost: 10 USD, time: 2h, visits: 4 }
start: build
stages:
  build:
    worker: builder
    checks: [test, lint]
    next: { passed: review, failed: build }

  # Somebody looks at it.
  review:
    worker: reviewer
    next:
      approved: ship
      changes: build
  ship:
    ask: Accept this change?
    next: { accept: done, reject: build }
";

fn route(on: &str, to: &str, line: usize) -> PlanRoute {
    PlanRoute {
        on: on.to_owned(),
        to: to.to_owned(),
        line,
    }
}

fn names(plan: &[PlanStage]) -> Vec<&str> {
    plan.iter().map(|stage| stage.name.as_str()).collect()
}

#[test]
fn a_plan_has_the_stages_with_their_lines() {
    let plan = read_plan(FEATURE);
    assert!(plan.complete);
    assert_eq!(plan.start.as_deref(), Some("build"));
    assert_eq!(plan.limits.visits, 4);
    assert_eq!(plan.limits.seconds, Some(7200));
    assert!((plan.limits.cost.unwrap().amount - 10.0).abs() < f64::EPSILON);
    let [build, review, ship] = plan.stages.as_slice() else {
        panic!("{:?}", plan.stages);
    };
    assert_eq!((build.from, build.to), (5, 8));
    assert_eq!(build.does, Some(Does::Work));
    assert_eq!(build.roles, ["builder"]);
    assert_eq!(build.gates, ["test", "lint"]);
    assert_eq!(build.visits, 4);
    assert_eq!(
        build.next,
        [route("passed", "review", 8), route("failed", "build", 8)]
    );
    assert_eq!((review.from, review.to), (11, 15));
    assert_eq!(
        review.next,
        [route("approved", "ship", 14), route("changes", "build", 15)]
    );
    assert_eq!((ship.from, ship.to), (16, 18));
    assert_eq!(ship.does, Some(Does::Ask));
    assert_eq!(ship.question.as_deref(), Some("Accept this change?"));
}

#[test]
fn short_forms_say_every_way() {
    let plan = read_plan(
        "stages:\n  a: { run: just test, next: b }\n  b: { worker: w, next: c }\n  c: { foreman: lead, workers: [w, x], limits: { visits: 1 }, next: done }\nlimits: { visits: 5 }\n",
    );
    let [a, b, c] = plan.stages.as_slice() else {
        panic!("{:?}", plan.stages);
    };
    assert_eq!(a.command.as_deref(), Some("just test"));
    assert_eq!(
        a.next,
        [route("passed", "b", 2), route("failed", "stopped", 2)]
    );
    assert_eq!(b.next, [route("finished", "c", 3)]);
    assert_eq!((b.from, b.to), (3, 3));
    assert_eq!(c.roles, ["lead", "w", "x"]);
    // What a foreman's stage says about visits doesn't hold, so the plan doesn't show it.
    assert_eq!((c.visits, c.does), (5, Some(Does::Foreman)));
}

#[test]
fn a_stage_of_only_checks_has_nobody_in_it() {
    let plan = read_plan("stages:\n  a: { checks: [test, lint], next: b }\n");
    let [a] = plan.stages.as_slice() else {
        panic!("{:?}", plan.stages);
    };
    assert_eq!(a.does, Some(Does::Check));
    assert_eq!(a.gates, ["test", "lint"]);
    assert!(a.roles.is_empty());
    assert_eq!(
        a.next,
        [route("passed", "b", 2), route("failed", "stopped", 2)]
    );
}

#[test]
fn mistakes_leave_what_can_be_read() {
    // Wrong words and missing things don't hide the rest.
    let plan = read_plan(
        "start: nowhere\nstages:\n  a: nothing\n  b:\n    wroker: x\n    next: missing\n  c: { ask: Ok?, next: { } }\n",
    );
    assert!(plan.complete);
    assert_eq!(names(&plan.stages), ["a", "b", "c"]);
    assert_eq!(plan.stages[1].does, None);
    assert_eq!(plan.stages[1].next, [route("finished", "missing", 6)]);
    assert_eq!(plan.stages[2].next, []);

    // Text that isn't YAML gives what is before the mistake.
    let broken = FEATURE.replace("    ask: Accept this change?", "    ask: Accept: this");
    let plan = read_plan(&broken);
    assert!(!plan.complete);
    assert_eq!(names(&plan.stages), ["build", "review", "ship"]);
    let plan = read_plan(&FEATURE.replace("[test, lint]", "[test, lint"));
    assert!(!plan.complete);
    assert_eq!(names(&plan.stages), ["build"]);

    for text in [
        "",
        "[",
        "- a\n",
        "stages: 3\n",
        "\u{feff}name: x\n",
        "a: *b\n",
    ] {
        assert_eq!(read_plan(text).stages, [], "{text:?}");
    }
    let deep = "[".repeat(10_000);
    assert!(!read_plan(&deep).complete);
}

#[test]
fn a_text_is_checked_as_its_file_would_be() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("feature");
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factories/feature");
    fs::create_dir_all(folder.join("workers")).unwrap();
    for worker in fs::read_dir(examples.join("workers")).unwrap() {
        let worker = worker.unwrap();
        fs::copy(
            worker.path(),
            folder.join("workers").join(worker.file_name()),
        )
        .unwrap();
    }
    fs::write(folder.join("factory.yaml"), "nonsense: [\n").unwrap();

    assert_eq!(check_factory_text(&folder, Some("feature"), FEATURE), []);
    let wrong = FEATURE.replace("changes: build", "changes: biuld");
    let text = check_factory_text(&folder, Some("feature"), &wrong);
    fs::write(folder.join("factory.yaml"), &wrong).unwrap();
    assert_eq!(text, check(&folder).problems);
    assert_eq!(text[0].line, Some(15));
    assert_eq!(text[0].fix, "Did you mean `build`?");
}

#[test]
fn limits_for_one_run_have_the_words_of_a_factory() {
    let limits = parse_limits(&[
        ("cost", "0.5 EUR".to_owned()),
        ("tokens", "100".to_owned()),
        ("time", "90m".to_owned()),
        ("visits", "2".to_owned()),
    ])
    .unwrap();
    assert_eq!(limits.shown().seconds, Some(5400));
    assert_eq!(limits.visits, Some(2));
    assert!(parse_limits(&[]).unwrap().cost.is_none());
    for (name, value) in [
        ("cost", "10"),
        ("tokens", "0"),
        ("time", "soon"),
        ("money", "1"),
    ] {
        let said = parse_limits(&[(name, value.to_owned())]).unwrap_err();
        assert!(said.contains(name), "{said}");
    }
}
