//! Finding words in conversations.

use std::fs;

use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

fn start(server: &Server, text: &str, key: &str, product: Option<&str>) -> String {
    let new = json!({"text": text, "key": key, "product": product});
    let own = id(&server.post("/api/conversations", &new));
    wait_until("the end of the turn", || {
        let now = server.get(&format!("/api/conversations/{own}"));
        now["state"] == "ready" && now["turn"] == 1
    });
    own
}

fn find(server: &Server, query: &str) -> Value {
    let query = query.replace(' ', "%20");
    server.get(&format!("/api/conversations/search?{query}"))
}

fn ids(found: &Value) -> Vec<&str> {
    let all = found["conversations"].as_array().unwrap().iter();
    all.map(|one| one["ref"]["id"].as_str().unwrap()).collect()
}

/// The words of a hit, with those that were found in brackets.
fn shown(hit: &Value) -> String {
    let pieces = hit["text"].as_array().unwrap().iter();
    pieces
        .map(|piece| match piece["found"].as_bool() {
            Some(true) => format!("[{}]", piece["text"].as_str().unwrap()),
            _ => piece["text"].as_str().unwrap().to_owned(),
        })
        .collect()
}

#[test]
fn words_are_found_in_titles_messages_and_answers_and_lead_to_their_entry() {
    let script = json!([
        [{"run": "echo marmalade"}, {"say": "The rounding is <b>wrong</b> in receipts"}],
        [{"say": "Nothing about it"}],
    ]);
    let bench = Bench::talking(&script);
    let server = bench.serve();
    let first = start(&server, "Why one cent off?\nIn the Überweisung", "a", None);
    let second = start(&server, "Cents again", "b", Some("shop"));

    let found = find(&server, "text=rounding");
    assert_eq!(ids(&found), [first.as_str()]);
    let hit = &found["conversations"][0]["hits"][0];
    assert_eq!(hit["kind"], "answer");
    assert_eq!(shown(hit), "The [rounding] is <b>wrong</b> in receipts");
    let entry = hit["entry"].as_u64().unwrap();
    let path = format!("/api/conversations/{first}/entries?limit=100");
    let entries = server.get(&path);
    let mut all = entries["entries"].as_array().unwrap().iter();
    let there = all.find(|one| one["n"] == entry).unwrap();
    assert!(there["text"].as_str().unwrap().contains("rounding"));

    // All words have to be there, the last one may be a beginning, and accents don't count.
    for (text, wanted) in [
        ("uberweis", vec![first.as_str()]),
        ("cent off", vec![first.as_str()]),
        // The newest first.
        ("cent", vec![second.as_str(), first.as_str()]),
        ("cent nowhere", vec![]),
        // Neither is what an engine ran, or its output, or how Flab calls things.
        ("marmalade", vec![]),
        ("message", vec![]),
        // Nothing of it is a command of the search.
        ("cent%22%20OR%20%22rounding", vec![]),
        ("*", vec![]),
        ("", vec![]),
    ] {
        let found = find(&server, &format!("text={text}"));
        assert_eq!(ids(&found), wanted, "{text}");
    }
    assert_eq!(
        ids(&find(&server, "text=cent&product=shop")),
        [second.as_str()]
    );
    let found = find(&server, "text=again");
    let kinds: Vec<_> = found["conversations"][0]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| (hit["kind"].as_str().unwrap(), hit["entry"].is_u64()))
        .collect();
    assert_eq!(kinds, [("title", false), ("message", true)]);

    // What is said later is found too, and another title takes the place of the old one.
    let change = json!({"title": "Zebra"});
    server.post(&format!("/api/conversations/{first}/change"), &change);
    assert_eq!(ids(&find(&server, "text=zebra")), [first.as_str()]);

    // The index is made again from the files.
    let places = |server: &Server| {
        let found = find(server, "text=cent");
        let all = found["conversations"].as_array().unwrap().iter();
        all.map(|one| (one["ref"].clone(), one["hits"].clone()))
            .collect::<Vec<_>>()
    };
    let before = places(&server);
    server.stop();
    for name in ["search.db", "entries.db", "flab.db"] {
        for end in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(bench.data().join(format!("{name}{end}")));
        }
    }
    let server = bench.serve();
    assert_eq!(places(&server), before);
}

#[test]
fn a_title_with_the_words_is_said_however_often_they_come_later() {
    let turn = json!([{"say": "Done"}]);
    let bench = Bench::talking(&json!([turn, turn, turn, turn, turn]));
    let server = bench.serve();
    let own = start(&server, "Marmalade", "0", None);
    let places = || {
        let found = find(&server, "text=marmalade");
        let one = &found["conversations"][0];
        let hits = one["hits"].as_array().unwrap().iter();
        let texts: Vec<_> = hits.map(shown).collect();
        let kind = one["hits"][0]["kind"].clone();
        (kind, texts, one["more_hits"] == true)
    };
    let (title, first) = ("[Marmalade]".to_owned(), "[Marmalade]".to_owned());
    assert_eq!(places(), (json!("title"), vec![title, first], false));
    for turn in 1..=4 {
        let message = json!({"text": format!("Marmalade {turn}"), "key": turn.to_string()});
        server.post(&format!("/api/conversations/{own}/messages"), &message);
        wait_until("the end of the turn", || {
            let now = server.get(&format!("/api/conversations/{own}"));
            now["state"] == "ready" && now["turn"] == turn + 1
        });
    }
    // The first message had them too, so there are more before the last three.
    let last = [
        "[Marmalade]",
        "[Marmalade] 2",
        "[Marmalade] 3",
        "[Marmalade] 4",
    ];
    let last = last.map(str::to_owned).to_vec();
    assert_eq!(places(), (json!("title"), last, true));
}

#[test]
fn what_an_agent_below_wrote_is_said_to_be_by_the_name_that_the_map_has() {
    let update = json!({"sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "A platypus"}});
    let params = json!({"rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
        "title": "Look around", "type": "update", "update": update});
    let send = json!({"send": ["opencode/session/child_update", params]});
    let params = json!({"rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
        "title": "Look around", "type": "status", "status": "completed"});
    let done = json!({"send": ["opencode/session/child_update", params]});
    let bench = Bench::talking(&json!([[send, done, {"say": "Done"}]]));
    let server = bench.serve();
    let own = start(&server, "Look", "a", None);
    let found = find(&server, "text=platypus");
    let hit = &found["conversations"][0]["hits"][0];
    assert_eq!(hit["below"], true, "{found}");
    let conversation = server.get(&format!("/api/conversations/{own}"));
    let agents = conversation["agents"].as_array().unwrap();
    let on_map = agents.iter().find(|one| one["id"] == "a").unwrap();
    assert_eq!(on_map["title"], "Look around", "{conversation}");
    assert_eq!(hit["by"], on_map["title"], "{found}");
}
