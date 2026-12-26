//! The library against the lines of the contract, without WebAssembly.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use flab_connector::{
    Answered, Flab, Init, Problem, State, Ticket, Type, Value, Who, json, run_with,
};

/// Runs `main` with these lines from Flab, and gives what it wrote.
fn talk(
    lines: &[Value],
    main: impl FnOnce(&Flab) -> Result<(), Problem>,
) -> (Result<(), ()>, Vec<Value>) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let into = said.clone();
    let mut heard: VecDeque<_> = lines.iter().map(Value::to_string).collect();
    let end = run_with(
        main,
        move |line| into.borrow_mut().push(serde_json::from_str(line).unwrap()),
        move || heard.pop_front(),
    );
    let said = said.borrow().clone();
    (end, said)
}

fn first() -> Value {
    json!({"flab": 1, "give": "flab/ticket", "settings": {"server": "https://t.example"}, "secrets": ["token"]})
}

#[test]
fn asks_and_gives() {
    let answers = [
        first(),
        json!({"answer": 1, "fetch": {"status": 201, "url": "https://t.example/a",
            "headers": [["X-Next", "2"]], "base64": "WzFd"}}),
        json!({"answer": 2, "run": {"code": 3, "text": "out", "errors": "bad"}}),
    ];
    let (end, said) = talk(&answers, |flab| {
        assert_eq!(flab.setting("server"), "https://t.example");
        assert_eq!(flab_connector::encode("a b/ñ-1"), "a%20b%2F%C3%B1-1");
        assert!(flab.signed_in());
        let init = Init {
            method: "POST",
            headers: &[("content-type", "application/json")],
            body: Some("{}"),
        };
        let answer = flab.fetch_with("https://t.example/a", init)?;
        assert!(answer.ok());
        assert_eq!(answer.header("x-next"), Some("2"));
        assert_eq!(answer.json::<Vec<u8>>()?, [1]);
        let ran = flab.run("gh", &["api"])?;
        assert_eq!(
            (ran.code, &*ran.output, &*ran.errors),
            (Some(3), "out", "bad")
        );
        flab.ticket(Ticket {
            milestone: Some(None),
            kind: Some(Type::Change),
            from: Some(Who::Outside),
            answered: Some(Answered::No),
            ..Ticket::new("A-1", "One", "https://t.example/1", State::Closed)
        });
        flab.count(9);
        flab.note("More there.");
        Ok(())
    });
    assert_eq!(end, Ok(()));
    assert_eq!(
        said,
        [
            json!({"ask": 1, "fetch": {"url": "https://t.example/a", "method": "POST",
                "headers": [["content-type", "application/json"]], "text": "{}"}}),
            json!({"ask": 2, "run": {"program": "gh", "args": ["api"]}}),
            json!({"ticket": {"id": "A-1", "title": "One", "url": "https://t.example/1",
                "state": "closed", "milestone": null, "type": "change", "from": "outside",
                "answered": "no"}}),
            json!({"count": 9}),
            json!({"note": "More there."}),
        ]
    );
}

#[test]
fn a_question_without_an_answer_becomes_a_problem() {
    let failed = json!({"answer": 1, "failed": {"why": "network", "message": "No server."}});
    let (end, said) = talk(&[first(), failed], |flab| {
        flab.fetch("https://t.example")?;
        Ok(())
    });
    assert_eq!(end, Err(()));
    assert_eq!(
        said[1],
        json!({"problem": "No server.", "todo": "Look at the connection, or try again later."})
    );
}

#[test]
#[should_panic(expected = "there is no setting `url` that the code can read. There are: server.")]
fn a_setting_that_is_not_declared_is_a_mistake() {
    let _ = talk(&[first()], |flab| {
        flab.setting("url");
        Ok(())
    });
}

/// Flab sends every declared setting, also an empty one, and only names those with a token.
#[test]
fn a_declared_setting_can_be_empty() {
    let first = json!({"settings": {"filter": ""}, "secrets": ["token"]});
    let (end, _) = talk(&[first], |flab| {
        assert_eq!((flab.setting("filter"), flab.setting("token")), ("", ""));
        Ok(())
    });
    assert_eq!(end, Ok(()));
}
