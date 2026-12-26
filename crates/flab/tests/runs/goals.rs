//! Work items below another one, their links, and the conversations that work on them. See
//! `docs/decisions/0104-a-goal-and-its-notes.md`.

use std::fs;
use std::time::Instant;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};
use crate::tools::{ready, serve};

fn add(server: &Server, text: &str) -> String {
    id(&server.post("/api/work", &json!({"text": text})))
}

fn below(server: &Server, above: &str, text: &str) -> String {
    id(&server.post("/api/work", &json!({"text": text, "part_of": above})))
}

fn read(server: &Server, item: &str) -> Value {
    server.get(&format!("/api/work/{item}"))
}

/// Asks to put an item below another one, with the revision that it has now.
fn put(server: &Server, item: &str, above: Option<&str>) -> (u16, Value) {
    let change = json!({"revision": read(server, item)["revision"], "part_of": above});
    let path = format!("/api/work/{item}/change");
    server.request("POST", &path, Some(&change))
}

fn lines(bench: &Bench, item: &str) -> Vec<Value> {
    let file = bench.data().join("work").join(format!("{item}.jsonl"));
    let text = fs::read_to_string(file).unwrap();
    let lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
    lines.collect()
}

/// What the files say, without Flab: the item that each one names as the one above.
fn named(bench: &Bench, item: &str) -> Option<String> {
    let named = lines(bench, item).into_iter().rev();
    let last = named.filter_map(|line| line.get("part_of").cloned()).next();
    last.and_then(|above| above.as_str().map(str::to_owned))
}

fn refused(answer: &(u16, Value), words: &str) {
    let (status, body) = answer;
    assert_eq!(*status, 400, "{body}");
    assert!(body["error"].as_str().unwrap().contains(words), "{body}");
}

#[test]
fn there_are_two_levels_and_no_circle() {
    let bench = Bench::simple();
    let server = bench.serve();
    let [goal, item, other] = ["Sell abroad", "Prices in euros", "Tax"].map(|it| add(&server, it));

    refused(&put(&server, &goal, Some(&goal)), "part of itself");
    let (status, answer) = put(&server, &item, Some("nothing"));
    assert_eq!(status, 404, "{answer}");
    let (status, shown) = put(&server, &item, Some(&goal));
    assert_eq!((status, &shown["part_of"]), (200, &json!(goal)), "{shown}");
    assert_eq!(
        lines(&bench, &item)[1]["by"],
        json!({"who": "account", "through": "api"})
    );
    assert_eq!(
        read(&server, &goal)["below"],
        json!({"open": 1, "closed": 0})
    );

    // A circle, and a third level from below and from above.
    refused(&put(&server, &goal, Some(&item)), "below");
    refused(&put(&server, &other, Some(&item)), "two levels");
    refused(&put(&server, &goal, Some(&other)), "two levels");
    let (status, answer) = server.request(
        "POST",
        "/api/work",
        Some(&json!({"text": "Deeper", "part_of": item})),
    );
    refused(&(status, answer), "two levels");
    // Nothing of it is in a file.
    assert_eq!(lines(&bench, &goal).len(), 1);
    assert_eq!(lines(&bench, &other).len(), 1);
    assert_eq!(server.get("/api/work")["work"].as_array().unwrap().len(), 3);

    // The same again adds nothing. Taking it away does, and then the other way round is fine.
    assert_eq!(put(&server, &item, Some(&goal)).0, 200);
    assert_eq!(lines(&bench, &item).len(), 2);
    let (status, alone) = put(&server, &item, None);
    assert_eq!((status, alone.get("part_of")), (200, None), "{alone}");
    assert_eq!(read(&server, &goal).get("below"), None);
    assert_eq!(put(&server, &goal, Some(&item)).0, 200);
    assert_eq!(
        read(&server, &item)["below"],
        json!({"open": 1, "closed": 0})
    );

    // Whoever saw an older state of the same field is told, as for every field.
    let late = json!({"revision": 1, "part_of": other});
    let (status, answer) = server.request("POST", &format!("/api/work/{goal}/change"), Some(&late));
    assert_eq!(status, 409, "{answer}");
}

/// Two programs change at once, many times. Whatever each of them is told, the files never say
/// more than two levels.
#[test]
fn two_programs_at_once_make_no_third_level() {
    let bench = Bench::simple();
    let servers = [bench.serve(), bench.serve()];
    let at_once = |first: (&str, &str), second: (&str, &str)| -> [u16; 2] {
        std::thread::scope(|scope| {
            let asking = [first, second].map(|(item, above)| {
                let server = &servers[usize::from(item == second.0)];
                scope.spawn(move || put(server, item, Some(above)).0)
            });
            asking.map(|one| one.join().unwrap())
        })
    };
    for round in 0..40 {
        let [a, b, c] = ["a", "b", "c"].map(|name| add(&servers[0], &format!("{name} {round}")));
        // A third level from both sides, or a circle.
        let answers = if round % 2 == 0 {
            at_once((&b, &a), (&c, &b))
        } else {
            at_once((&a, &b), (&b, &a))
        };
        assert!(answers.contains(&200), "{answers:?}");
        assert!(answers.contains(&400), "{answers:?}");
        for item in [&a, &b, &c] {
            let above = named(&bench, item);
            let over = above.as_ref().and_then(|above| named(&bench, above));
            assert_eq!(over, None, "round {round}: {item} is below {above:?}");
            assert_ne!(above.as_ref(), Some(item));
        }
        // Both programs say the same afterwards, and find nothing wrong.
        for server in &servers {
            for item in [&a, &b, &c] {
                let shown = read(server, item);
                assert_eq!(shown["problems"], json!([]), "{shown}");
                assert_eq!(shown["part_of"].as_str(), named(&bench, item).as_deref());
            }
        }
    }
}

/// After a copy by hand, a file can say anything. The item then stands alone and says why.
#[test]
fn a_file_that_says_something_else_makes_no_parent() {
    let bench = Bench::simple();
    let server = bench.serve();
    let [top, middle, low, own] = ["Top", "Middle", "Low", "Own"].map(|it| add(&server, it));
    assert_eq!(put(&server, &middle, Some(&top)).0, 200);
    let write = |item: &str, above: &str| {
        let file = bench.data().join("work").join(format!("{item}.jsonl"));
        let line = json!({"at": "2026-12-25T10:00:00Z", "type": "work.changed", "part_of": above});
        let before = fs::read_to_string(&file).unwrap();
        fs::write(&file, format!("{before}{line}\n")).unwrap();
    };
    write(&low, &middle);
    write(&own, &own);
    let gone = add(&server, "Gone");
    write(&gone, "nowhere");
    let odd = add(&server, "Odd");
    write(&odd, "../../etc");

    let shown = |item: &str| read(&server, item);
    assert_eq!(shown(&middle)["part_of"], json!(top));
    assert_eq!(shown(&top)["below"], json!({"open": 1, "closed": 0}));
    for (item, why) in [
        (&low, "part of another one itself"),
        (&own, "part of itself"),
        (&gone, "no such work item"),
        (&odd, "isn't the id"),
    ] {
        let shown = shown(item);
        assert_eq!(shown.get("part_of"), None, "{shown}");
        let problems = shown["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{shown}");
        assert!(problems[0].as_str().unwrap().contains(why), "{shown}");
    }
    assert_eq!(shown(&middle).get("below"), None);
    // The list says the same as each item.
    let all = server.get("/api/work");
    for listed in all["work"].as_array().unwrap() {
        assert_eq!(*listed, shown(&id(listed)));
    }
    let under = server.get(&format!("/api/work?part_of={middle}"));
    assert_eq!(under["work"], json!([]));
    // And the next change of it by Flab is as careful as ever.
    refused(&put(&server, &top, Some(&gone)), "two levels");
}

/// A Flab that doesn't know the fields only adds lines of its own. They are still there afterwards.
#[test]
fn a_line_without_the_fields_leaves_them() {
    let bench = Bench::simple();
    let server = bench.serve();
    let goal = add(&server, "Sell abroad");
    let item = below(&server, &goal, "Prices in euros");
    let file = bench.data().join("work").join(format!("{item}.jsonl"));
    let before = fs::read_to_string(&file).unwrap();
    let older = json!({"at": "2026-12-25T10:00:00Z", "type": "work.changed", "next_step": "Ask"});
    fs::write(&file, format!("{before}{older}\n")).unwrap();
    let shown = read(&server, &item);
    assert_eq!(
        (&shown["part_of"], &shown["next_step"], &shown["revision"]),
        (&json!(goal), &json!("Ask"), &json!(2)),
        "{shown}"
    );
    assert!(
        fs::read_to_string(&file).unwrap().starts_with(&before),
        "nothing was written over"
    );
    // The first line of an item that was made below another one says so itself.
    assert_eq!(lines(&bench, &item)[0]["part_of"], json!(goal));
}

#[test]
fn closing_in_every_order_changes_nothing_else() {
    let bench = Bench::simple();
    let server = bench.serve();
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for order in orders {
        let goal = add(&server, "Sell abroad");
        let all = [
            goal.clone(),
            below(&server, &goal, "Prices in euros"),
            below(&server, &goal, "Tax"),
        ];
        let states = || {
            all.clone()
                .map(|item| read(&server, &item)["state"].clone())
        };
        let revisions = || {
            all.clone()
                .map(|item| read(&server, &item)["revision"].clone())
        };
        let mut closed = 0;
        for which in order {
            let (before, before_revisions) = (states(), revisions());
            server.post(&format!("/api/work/{}/close", all[which]), &json!({}));
            let (after, after_revisions) = (states(), revisions());
            for other in (0..3).filter(|other| *other != which) {
                assert_eq!(before[other], after[other], "{order:?}");
                assert_eq!(before_revisions[other], after_revisions[other], "{order:?}");
            }
            assert_eq!(after[which], "closed");
            closed += u32::from(which != 0);
            assert_eq!(
                read(&server, &goal)["below"],
                json!({"open": 2 - closed, "closed": closed}),
                "{order:?}"
            );
        }
        // Opening one again is as alone.
        server.post(&format!("/api/work/{}/reopen", all[1]), &json!({}));
        assert_eq!(states(), ["closed", "open", "closed"]);
    }
}

#[test]
fn a_goal_is_over_products_and_has_many_items() {
    let bench = Bench::simple();
    let server = bench.serve();
    let goal = add(&server, "Sell abroad");
    let products = [Some("shop"), Some("billing"), Some("site"), None];
    for (number, product) in products.iter().cycle().take(200).enumerate() {
        let new = json!({"text": format!("Step {number}"), "part_of": goal, "product": product});
        server.post("/api/work", &new);
    }
    add(&server, "Something else");
    let start = Instant::now();
    let shown = read(&server, &goal);
    let under = server.get(&format!("/api/work?part_of={goal}"));
    let all = server.get("/api/work");
    let took = start.elapsed();
    assert_eq!(shown["below"], json!({"open": 200, "closed": 0}));
    assert_eq!(under["work"].as_array().unwrap().len(), 200);
    assert_eq!(all["work"].as_array().unwrap().len(), 202);
    // Three looks at 200 items, which are counted each time.
    assert!(took.as_millis() < 3_000, "{took:?}");

    for (product, count) in [("shop", 50), ("billing", 50), ("site", 50)] {
        let path = format!("/api/work?part_of={goal}&product={product}");
        let found = server.get(&path);
        let found = found["work"].as_array().unwrap();
        assert_eq!(found.len(), count);
        assert!(found.iter().all(|work| work["part_of"] == json!(goal)));
    }
    let some = &under["work"][7];
    server.post(&format!("/api/work/{}/close", id(some)), &json!({}));
    assert_eq!(
        read(&server, &goal)["below"],
        json!({"open": 199, "closed": 1})
    );
    let open = server.get(&format!("/api/work?part_of={goal}&state=open"));
    assert_eq!(open["work"].as_array().unwrap().len(), 199);
    // One more is no problem for a person. The limit is for agents, which come later.
    below(&server, &goal, "Step 200");
    // Closing the goal closes nothing.
    server.post(&format!("/api/work/{goal}/close"), &json!({}));
    assert_eq!(
        read(&server, &goal)["below"],
        json!({"open": 200, "closed": 1})
    );
}

/// Somebody clicks on a link, so only a person adds one, and only to the web.
#[test]
fn only_a_person_adds_a_link_and_only_to_the_web() {
    let bench = Bench::simple();
    let asks = "kind: tool\ntitle: Asks\nreads: [flab/work]\nrequests: [flab/work.change]\n";
    bench.write("flab/tools/asks/extension.yaml", asks);
    bench.write("flab/tools/asks/main.ts", "document.title = 'x'\n");
    let server = serve(&bench);
    ready(&server, "asks");
    let page = Page::open(&bench, &server);
    let [goal, item] = ["Sell abroad", "Prices in euros"].map(|it| add(&server, it));
    let path = format!("/api/work/{goal}/change");
    let link = |url: &str| json!({"url": url, "title": "Billing docs"});
    let with = |links: Value| json!({"revision": 1, "links": links});

    // A tool of your own can put an item below another one, after the page asked you. No tool, no
    // program with the token and no command can add a link.
    let tool = Some("local/asks");
    let move_it = json!({"revision": 1, "part_of": goal});
    let (status, moved) = page.post(&format!("/api/work/{item}/change"), tool, &move_it);
    assert_eq!((status, &moved["part_of"]), (200, &json!(goal)), "{moved}");
    assert_eq!(moved["changed_by"]["claimed_name"], "local/asks");
    let links = with(json!([link("https://example.com/docs")]));
    let (status, answer) = page.post(&path, tool, &links);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post(&path, Some("flab/work-item"), &links);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = server.request("POST", &path, Some(&links));
    assert_eq!(status, 403, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("only a person"),
        "{answer}"
    );
    assert_eq!(lines(&bench, &goal).len(), 1);

    for (links, why) in [
        (json!([link("javascript:alert(1)")]), "web address"),
        (json!([link("file:///etc/passwd")]), "web address"),
        (json!([link("ftp://example.com/a")]), "web address"),
        (json!([link("https://example.com/a b")]), "web address"),
        (json!([link("example.com")]), "web address"),
        (
            json!([{"url": "https://example.com", "title": " "}]),
            "title",
        ),
        (
            json!([{"url": "https://example.com", "title": "Two\nlines"}]),
            "title",
        ),
        (
            json!([link("https://example.com"), link("https://example.com")]),
            "twice",
        ),
        (
            json!([{"url": "https://example.com", "title": "x", "connection": "forkline"}]),
            "or none",
        ),
        (
            (0..21)
                .map(|number| link(&format!("https://example.com/{number}")))
                .collect(),
            "at most 20",
        ),
    ] {
        let answer = page.post(&path, None, &with(links));
        refused(&answer, why);
    }
    assert_eq!(lines(&bench, &goal).len(), 1);

    let twenty: Value = (0..20)
        .map(|number| link(&format!("https://example.com/{number}")))
        .collect();
    let (status, shown) = page.post(&path, None, &with(twenty.clone()));
    assert_eq!((status, &shown["links"]), (200, &twenty), "{shown}");
    let known = json!([{
        "url": "http://forkline.example/tasks/t1", "title": "The foreman",
        "connection": "forkline", "id": "t1",
    }]);
    let change = json!({"revision": 2, "links": known});
    let (status, shown) = page.post(&path, None, &change);
    assert_eq!((status, &shown["links"]), (200, &known), "{shown}");
    let last = lines(&bench, &goal).pop().unwrap();
    assert_eq!(last["links"], known);
    assert_eq!(last["by"], json!({"who": "person", "through": "page"}));
    // Without any, the field is gone, with `null` or with an empty list.
    let change = json!({"revision": 3, "links": []});
    let (status, shown) = page.post(&path, None, &change);
    assert_eq!((status, shown.get("links")), (200, None), "{shown}");
    assert_eq!(lines(&bench, &goal).pop().unwrap()["links"], Value::Null);
    // The history has every list that there was.
    let history = server.get(&format!("/api/work/{goal}/history"));
    assert_eq!(history["history"].as_array().unwrap().len(), 4);
}

fn talk(page: &Page, text: &str, works_on: Option<&str>) -> (u16, Value) {
    let new = json!({"text": text, "key": text, "works_on": works_on});
    page.post("/api/conversations", None, &new)
}

/// A conversation works on a work item only after a person's press, because the notes of a goal
/// come with it.
#[test]
fn a_conversation_works_on_a_work_item_after_a_press() {
    let bench =
        Bench::talking(&json!([[{"say": "Fine."}], [{"say": "Fine."}], [{"say": "Fine."}]]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let goal = add(&server, "Sell abroad");
    let item = below(&server, &goal, "Prices in euros");
    let other = add(&server, "Something else");

    // Not a program with the token, not a tool, and not for something that isn't there.
    let new = json!({"text": "Go on", "key": "k1", "works_on": goal});
    let (status, answer) = server.request("POST", "/api/conversations", Some(&new));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post("/api/conversations", Some("flab/work-item"), &new);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = talk(&page, "Go on", Some("nothing"));
    assert_eq!(status, 404, "{answer}");
    let none = server.get("/api/conversations");
    assert_eq!(none["conversations"], json!([]));

    let (status, first) = talk(&page, "Go on with the goal", Some(&goal));
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["work"]["id"], json!(goal));
    let kept = bench.talk_dir(&id(&first)).join("works_on.jsonl");
    let line: Value = serde_json::from_str(fs::read_to_string(&kept).unwrap().trim()).unwrap();
    assert_eq!(
        (&line["type"], &line["work"], &line["by"]),
        (
            &json!("works_on.changed"),
            &json!(goal),
            &json!({"who": "person", "through": "page"})
        )
    );
    let (_, second) = talk(&page, "Do the prices", Some(&item));
    let (_, third) = talk(&page, "About nothing", None);
    assert_eq!(third.get("work"), None);

    let on = |work: &str| -> Vec<String> {
        let found = server.get(&format!("/api/conversations?work={work}"));
        let mut found: Vec<_> = found["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .map(id)
            .collect();
        found.sort();
        found
    };
    let sorted = |mut ids: Vec<String>| {
        ids.sort();
        ids
    };
    // Whatever works on an item of a goal works for the goal.
    assert_eq!(on(&goal), sorted(vec![id(&first), id(&second)]));
    assert_eq!(on(&item), [id(&second)]);
    assert_eq!(on(&other), [""; 0]);

    // Later, with a press in the conversation. One works on one item at most.
    let change = |conversation: &Value, body: Value, tool: Option<&str>| {
        let path = format!("/api/conversations/{}/change", id(conversation));
        page.post(&path, tool, &body)
    };
    let (status, now) = change(&third, json!({"works_on": other}), None);
    assert_eq!((status, &now["work"]["id"]), (200, &json!(other)), "{now}");
    let (status, now) = change(&third, json!({"works_on": item}), None);
    assert_eq!((status, &now["work"]["id"]), (200, &json!(item)), "{now}");
    assert_eq!(on(&other), [""; 0]);
    assert_eq!(on(&goal).len(), 3);
    wait_until("the list to say so", || {
        let all = server.get("/api/conversations");
        let all = all["conversations"].as_array().unwrap();
        all.iter().all(|one| one["work"].is_object())
    });
    let (status, answer) = change(&third, json!({"works_on": other}), Some("flab/work-item"));
    assert_eq!(status, 403, "{answer}");
    let path = format!("/api/conversations/{}/change", id(&third));
    let body = json!({"works_on": other});
    let (status, answer) = server.request("POST", &path, Some(&body));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = change(&third, json!({"works_on": item, "title": "New"}), None);
    assert_eq!(status, 400, "{answer}");
    let (status, now) = change(&third, json!({"works_on": null}), None);
    assert_eq!((status, now.get("work")), (200, None), "{now}");
    assert_eq!(on(&goal).len(), 2);
    // Every press is in the file, and nothing else of the conversation changed.
    let kept = bench.talk_dir(&id(&third)).join("works_on.jsonl");
    assert_eq!(fs::read_to_string(kept).unwrap().lines().count(), 3);
    assert_eq!(now["title"], third["title"]);
}
