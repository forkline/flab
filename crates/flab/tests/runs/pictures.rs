//! Pictures in a message over HTTP: what is taken, who may, that none is lost or doubled, and how
//! it comes back.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

/// A GIF of one black pixel, or said to be of this many.
fn gif(width: u16, height: u16) -> Vec<u8> {
    let (w, h) = (width.to_le_bytes(), height.to_le_bytes());
    [
        b"GIF89a".as_slice(),
        &w,
        &h,
        b"\x80\0\0\0\0\0\xff\xff\xff\x2c\0\0\0\0",
        &w,
        &h,
        b"\0\x02\x02\x44\x01\0\x3b",
    ]
    .concat()
}

/// The same with as many frames as it takes to have this many bytes.
fn long_gif(bytes: usize) -> Vec<u8> {
    let mut long = gif(1, 1);
    long.pop();
    while long.len() < bytes {
        long.extend_from_slice(b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0");
    }
    long.push(0x3b);
    long
}

struct Got {
    status: u16,
    head: String,
    body: Vec<u8>,
}

/// A request with a body of bytes, and an answer of bytes.
fn exchange(server: &Server, method: &str, path: &str, token: bool, body: &[u8]) -> Got {
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n",
        server.address,
        body.len()
    );
    if token {
        head += &format!("Authorization: Bearer {}\r\n", server.token);
    }
    head += "\r\n";
    let mut stream = TcpStream::connect(&server.address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.write_all(head.as_bytes()).unwrap();
    // One that is too large is answered before it is all there.
    let _ = stream.write_all(body);
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let end = answer.windows(4).position(|one| one == b"\r\n\r\n");
    let end = end.expect("an answer with a head");
    let head = String::from_utf8(answer[..end].to_vec()).unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    Got {
        status,
        head: head.to_lowercase(),
        body: answer[end + 4..].to_vec(),
    }
}

fn upload(server: &Server, name: &str, bytes: &[u8]) -> (u16, Value) {
    let path = format!("/api/pictures?name={name}");
    let got = exchange(server, "POST", &path, true, bytes);
    let answer = serde_json::from_slice(&got.body);
    let answer = answer.unwrap_or_else(|_| panic!("not JSON: {}", got.head));
    (got.status, answer)
}

/// Uploads it and returns its id.
fn add(server: &Server, bytes: &[u8]) -> String {
    let (status, picture) = upload(server, "shot.gif", bytes);
    assert_eq!(status, 200, "{picture}");
    picture["id"].as_str().unwrap().to_owned()
}

fn wait_for(server: &Server, conversation: &str, state: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{conversation} to be {state}"), || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["state"] == state
    });
    last
}

/// The messages of the person in the conversation, as the page shows them.
fn messages(server: &Server, conversation: &str) -> Vec<Value> {
    let entries = server.get(&format!("/api/conversations/{conversation}/entries"));
    let all = entries["entries"].as_array().unwrap().iter();
    all.filter(|one| one["type"] == "message")
        .cloned()
        .collect()
}

/// What the engine got with its prompts.
fn engine_got(bench: &Bench) -> Vec<Value> {
    let session = fs::read(bench.path("talk.json")).unwrap();
    let session: Value = serde_json::from_slice(&session).unwrap();
    session["pictures"].as_array().cloned().unwrap_or_default()
}

fn kept(folder: &Path) -> usize {
    fs::read_dir(folder).map_or(0, |all| all.count())
}

fn takes_pictures(turns: usize) -> Value {
    Value::Array(vec![json!([{"say": "takes_pictures"}]); turns])
}

#[test]
fn a_picture_goes_with_its_message_once_and_is_there_after_a_restart() {
    let bench = Bench::talking(&takes_pictures(4));
    let server = bench.serve();
    let (status, picture) = upload(&server, "..%2F..%2Fetc%2Fshot.gif", &gif(2, 3));
    assert_eq!(status, 200, "{picture}");
    let first = picture["id"].as_str().unwrap();
    let about = json!({"id": first, "mime": "image/gif", "bytes": gif(2, 3).len(), "width": 2,
        "height": 3, "name": "shot.gif"});
    assert_eq!(picture, about);
    let waiting = bench.data().join("pictures");
    assert_eq!(kept(&waiting), 2);

    let new = json!({"text": "What is this?", "pictures": [first], "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    wait_for(&server, &own, "ready");
    // Sent again, as after an answer that got lost.
    assert_eq!(id(&server.post("/api/conversations", &new)), own);
    assert_eq!(messages(&server, &own).len(), 1);
    assert_eq!(messages(&server, &own)[0]["pictures"], json!([about]));
    assert_eq!(engine_got(&bench).len(), 1);
    assert_eq!(engine_got(&bench)[0]["mimeType"], "image/gif");
    let folder = bench.talk_dir(&own).join("pictures");
    assert_eq!((kept(&waiting), kept(&folder)), (0, 2));
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&folder), mode(&folder.join(first))), (0o700, 0o600));

    // One that is only a picture, sent twice.
    let second = add(&server, &gif(4, 4));
    let path = format!("/api/conversations/{own}/messages");
    let next = json!({"text": "", "pictures": [second], "key": "k2"});
    server.post(&path, &next);
    server.post(&path, &next);
    wait_for(&server, &own, "ready");
    assert_eq!(messages(&server, &own).len(), 2);
    assert_eq!(engine_got(&bench).len(), 2);
    let other = json!({"text": "", "pictures": [first], "key": "k2"});
    let (status, answer) = server.request("POST", &path, Some(&other));
    assert_eq!(status, 409, "{answer}");
    let other = json!({"text": "Other", "pictures": [first], "key": "k1"});
    let (status, answer) = server.request("POST", "/api/conversations", Some(&other));
    assert_eq!(status, 409, "{answer}");

    server.stop();
    let server = bench.serve();
    assert_eq!(messages(&server, &own)[0]["pictures"], json!([about]));
    let path = format!("/api/conversations/{own}/pictures/{first}");
    let got = exchange(&server, "GET", &path, true, b"");
    assert_eq!((got.status, got.body), (200, gif(2, 3)), "{}", got.head);
    for header in [
        "content-type: image/gif",
        "x-content-type-options: nosniff",
        "content-security-policy: default-src 'none'; sandbox",
        "cross-origin-resource-policy: same-origin",
        "cache-control: no-store",
    ] {
        assert!(got.head.contains(header), "{header} not in {}", got.head);
    }
    assert_eq!(exchange(&server, "GET", &path, false, b"").status, 401);

    // Only a picture that a message of this conversation names.
    let unused = add(&server, &gif(1, 1));
    let also = id(&server.post("/api/conversations", &json!({"text": "Hello", "key": "k3"})));
    wait_for(&server, &also, "ready");
    for path in [
        format!("/api/conversations/{also}/pictures/{first}"),
        format!("/api/conversations/{own}/pictures/{unused}"),
        format!("/api/conversations/{own}/pictures/{first}.json"),
        format!("/api/conversations/{own}/pictures/..%2Fsaid.jsonl"),
    ] {
        let got = exchange(&server, "GET", &path, true, b"");
        assert_eq!(got.status, 404, "{path}: {}", got.head);
    }

    let delete = format!("/api/conversations/{own}/delete");
    let look = server.post(&delete, &json!({}));
    let done = server.post(&delete, &json!({"sure": look["sure"]}));
    assert_eq!(done["done"], true, "{done}");
    assert!(!bench.talk_dir(&own).exists());
}

#[test]
fn what_is_no_picture_or_too_large_is_refused_with_the_reason_and_not_kept() {
    let bench = Bench::talking(&takes_pictures(1));
    let server = bench.serve();
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    for (bytes, wanted) in [
        (svg.to_vec(), "PNG, JPEG, GIF or WebP"),
        (b"plain words".to_vec(), "PNG, JPEG, GIF or WebP"),
        (b"\x89PNG\r\n\x1a\n".to_vec(), "can't be read"),
        (gif(3001, 1), "3001 by 1 pixels"),
        (long_gif(3_750_001), "one can have 3.75 MB"),
        // One byte more than is read at all.
        (vec![0; 8 * 1024 * 1024 + 1], "can have 3.75 MB"),
    ] {
        // The name says nothing about what it is.
        let (status, answer) = upload(&server, "shot.png", &bytes);
        assert_eq!(status, 400, "{wanted}: {answer}");
        let why = answer["error"].to_string();
        assert!(why.contains(wanted), "{wanted}: {why}");
    }
    let waiting = bench.data().join("pictures");
    assert_eq!(kept(&waiting), 0);
    assert_eq!(
        exchange(&server, "POST", "/api/pictures", false, &gif(1, 1)).status,
        401
    );
    assert_eq!(kept(&waiting), 0);

    // One that is taken out again, and one that waited for a day.
    let taken = add(&server, &gif(1, 1));
    server.post(&format!("/api/pictures/{taken}/remove"), &json!({}));
    assert_eq!(kept(&waiting), 0);
    let old = add(&server, &gif(1, 1));
    let before = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
    for entry in fs::read_dir(&waiting).unwrap() {
        let file = fs::File::options().write(true).open(entry.unwrap().path());
        file.unwrap().set_modified(before).unwrap();
    }
    let new = add(&server, &gif(1, 1));
    assert_eq!(kept(&waiting), 2);
    let start = json!({"text": "Look", "pictures": [old], "key": "k1"});
    let (status, answer) = server.request("POST", "/api/conversations", Some(&start));
    assert_eq!(status, 409, "{answer}");
    assert!(
        answer["error"].to_string().contains("add it again"),
        "{answer}"
    );

    // What a message and a conversation take.
    let refused = |pictures: &[String], status: u16, wanted: &str| {
        let body = json!({"text": "Look", "pictures": pictures, "key": "k2"});
        let (got, answer) = server.request("POST", "/api/conversations", Some(&body));
        assert_eq!(got, status, "{wanted}: {answer}");
        assert!(answer["error"].to_string().contains(wanted), "{answer}");
    };
    refused(&vec![new.clone(); 11], 400, "10 pictures at most");
    refused(&[new.clone(), new.clone()], 400, "twice");
    refused(&["../../token".to_owned()], 409, "add it again");
    let large: Vec<_> = (0..5).map(|_| add(&server, &long_gif(3_500_000))).collect();
    refused(&large, 409, "can have 14 MB together");
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"], json!([]));
}

/// As many bytes wait at once, and no more, also when they come at the same time.
#[test]
fn uploads_at_the_same_time_dont_take_more_room_together() {
    let bench = Bench::talking(&json!([]));
    let server = bench.serve();
    let first = add(&server, &gif(1, 1));
    server.post(&format!("/api/pictures/{first}/remove"), &json!({}));
    // Room for exactly one more. The file is only long, and takes none on the disk.
    let full = fs::File::create(bench.data().join("pictures/zzz")).unwrap();
    full.set_len(100_000_000 - 3_600_000).unwrap();
    let large = long_gif(3_500_000);
    let statuses: Vec<u16> = std::thread::scope(|scope| {
        let all = [(); 8].map(|()| scope.spawn(|| upload(&server, "shot.gif", &large).0));
        all.map(|one| one.join().unwrap()).to_vec()
    });
    let taken = statuses.iter().filter(|status| **status == 200).count();
    let refused = statuses.iter().filter(|status| **status == 409).count();
    assert_eq!((taken, refused), (1, 7), "{statuses:?}");
}

#[test]
fn a_conversation_takes_a_hundred_pictures_and_none_of_a_message_taken_back() {
    let bench = Bench::talking(&json!([]));
    let go = bench.path("go");
    bench.change_settings(|settings| {
        let mut turns = vec![json!([{"say": "takes_pictures"}, {"until_exists": go}])];
        turns.resize(12, json!([{"say": "takes_pictures"}]));
        settings["engines"]["opencode"][2] = Value::from(turns).to_string().into();
    });
    let server = bench.serve();
    let new = json!({"text": "First", "key": "k0"});
    let own = id(&server.post("/api/conversations", &new));
    wait_for(&server, &own, "working");
    let path = format!("/api/conversations/{own}/messages");
    let send = |pictures: &[String], key: &str| {
        let body = json!({"text": "Look", "pictures": pictures, "key": key});
        server.request("POST", &path, Some(&body))
    };
    for message in 0..10 {
        let ten: Vec<_> = (0..10).map(|_| add(&server, &gif(1, 1))).collect();
        let (status, answer) = send(&ten, &format!("k{}", message + 1));
        assert_eq!(status, 200, "{message}: {answer}");
    }
    let one = [add(&server, &gif(1, 1))];
    let (status, answer) = send(&one, "one");
    assert_eq!(status, 409, "{answer}");
    let why = "100 pictures at most: begin a new conversation";
    assert!(answer["error"].to_string().contains(why), "{answer}");

    // One that is taken back never reaches the engine, and counts no more.
    let about = server.get(&format!("/api/conversations/{own}"));
    let back = about["waiting"][9].clone();
    let change = format!("/api/conversations/{own}/change");
    server.post(&change, &json!({"take_back": back["id"]}));
    let (status, answer) = send(&one, "one");
    assert_eq!(status, 200, "{answer}");
    // And what was taken back can be sent again with the same pictures, once there is room.
    let again: Vec<String> = back["pictures"].as_array().unwrap()[..9]
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_owned())
        .collect();
    let (status, answer) = send(&again, "again");
    assert_eq!(status, 200, "{answer}");
}

/// A crash while a conversation is made leaves it out of sight, with its pictures.
#[test]
fn what_a_crash_left_unfinished_goes_after_a_day() {
    let bench = Bench::talking(&json!([]));
    let before = SystemTime::now() - Duration::from_secs(25 * 60 * 60);
    let [old, new] = [".new-old", ".new-now"].map(|name| {
        let folder = bench.data().join("conversations").join(name);
        fs::create_dir_all(folder.join("conversation/pictures")).unwrap();
        fs::write(folder.join("conversation/pictures/p1"), gif(1, 1)).unwrap();
        folder
    });
    fs::File::open(&old).unwrap().set_modified(before).unwrap();
    let _server = bench.serve();
    wait_until("the old one to be gone", || !old.exists());
    assert!(new.exists());
}

/// The pictures are a part of what was asked for, as the words and the choices are.
#[test]
fn a_first_message_sent_again_with_other_pictures_is_another_one() {
    let bench = Bench::talking(&takes_pictures(2));
    let server = bench.serve();
    let [first, other] = [gif(2, 2), gif(3, 3)].map(|bytes| add(&server, &bytes));
    let ask = |key: &str, pictures: &Value| {
        let new = json!({"text": "Look", "pictures": pictures, "key": key});
        server.request("POST", "/api/conversations", Some(&new))
    };
    let (status, made) = ask("k1", &json!([first]));
    assert_eq!(status, 200, "{made}");
    let own = id(&made);
    wait_for(&server, &own, "ready");
    for pictures in [
        json!([]),
        json!([other]),
        json!([first, other]),
        json!([first, "gone"]),
    ] {
        let (status, refused) = ask("k1", &pictures);
        assert_eq!(status, 409, "{pictures}: {refused}");
        assert_eq!(refused["conversation"], own.as_str(), "{pictures}");
    }
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
    assert_eq!(messages(&server, &own).len(), 1);
    assert_eq!(engine_got(&bench).len(), 1);

    // The same one goes on, and the other picture still waits for a message of its own.
    let (status, again) = ask("k1", &json!([first]));
    assert_eq!((status, id(&again)), (200, own.clone()), "{again}");
    let (status, next) = ask("k2", &json!([other]));
    assert_eq!(status, 200, "{next}");
    assert_ne!(id(&next), own);
    wait_for(&server, &id(&next), "ready");
}

/// A picture that a conversation has isn't one that waited too long.
#[test]
fn a_picture_of_another_conversation_is_said_to_be_there() {
    let bench = Bench::talking(&takes_pictures(2));
    let server = bench.serve();
    let picture = add(&server, &gif(2, 2));
    let new = json!({"text": "Look", "pictures": [picture], "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    wait_for(&server, &own, "ready");
    let other = json!({"text": "Look", "pictures": [picture], "key": "k2"});
    let (status, answer) = server.request("POST", "/api/conversations", Some(&other));
    assert_eq!(status, 409, "{answer}");
    let why = "is in another conversation";
    assert!(answer["error"].to_string().contains(why), "{answer}");
}

#[test]
fn a_held_message_keeps_its_picture_until_it_goes() {
    let bench = Bench::talking(&json!([]));
    let go = bench.path("go");
    bench.change_settings(|settings| {
        let turns = json!([
            [{"say": "takes_pictures"}],
            [{"until_exists": go}, {"exit": 1}],
            [{"say": "one"}],
            [{"say": "two"}],
        ]);
        settings["engines"]["opencode"][2] = turns.to_string().into();
    });
    let server = bench.serve();
    let new = json!({"text": "First", "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    wait_for(&server, &own, "ready");
    let path = format!("/api/conversations/{own}/messages");
    server.post(&path, &json!({"text": "Work", "key": "k2"}));
    wait_for(&server, &own, "working");
    let picture = add(&server, &gif(5, 5));
    let held = json!({"text": "And this", "pictures": [picture], "key": "k3"});
    server.post(&path, &held);
    bench.let_go();
    let mut about = Value::Null;
    wait_until("the message to be held", || {
        about = server.get(&format!("/api/conversations/{own}"));
        about["waiting"][0]["pictures"][0]["id"] == picture.as_str() && !about["held"].is_null()
    });
    // Sent again while it is held, as after an answer that got lost: it stays held.
    let again = server.post(&path, &held);
    assert!(!again["held"].is_null(), "{again:#}");
    assert_eq!(again["waiting"].as_array().unwrap().len(), 1);
    assert_eq!(engine_got(&bench), Vec::<Value>::new());

    server.post(&path, &json!({"text": "Go on", "key": "k4"}));
    wait_until("both to have gone", || {
        engine_got(&bench).len() == 1
            && server.get(&format!("/api/conversations/{own}"))["state"] == "ready"
    });
    assert_eq!(engine_got(&bench).len(), 1);
    let all = messages(&server, &own);
    let with: Vec<_> = all
        .iter()
        .filter(|one| !one["pictures"].is_null())
        .collect();
    assert_eq!(with.len(), 1, "{all:#?}");
}

#[test]
fn a_first_message_that_waits_for_its_mode_keeps_its_picture_and_what_the_field_said() {
    let bench = Bench::talking(&takes_pictures(2));
    let modes = json!({"current": "free", "choices": [
        {"value": "ask", "name": "Ask", "_meta": {"flab/asks": "changes"}},
        {"value": "free", "name": "Free", "_meta": {"flab/asks": "never"}},
    ]});
    fs::write(bench.path("modes"), modes.to_string()).unwrap();
    bench.change_settings(|settings| {
        let file = format!("modes={}", bench.path("modes").display());
        let command = settings["engines"]["opencode"].as_array_mut().unwrap();
        command.push(file.into());
    });
    let server = bench.serve();
    let picture = add(&server, &gif(5, 5));
    let shown =
        json!({"type": "mode", "mode": "ask", "asks": "changes", "words": "Asks before changes"});
    let new = json!({"text": "Look", "pictures": [picture], "shown_mode": shown, "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    let path = format!("/api/conversations/{own}");
    let mut about = Value::Null;
    wait_until("the message to be held", || {
        about = server.get(&path);
        !about["held"].is_null()
    });
    let why = "the engine began in the mode “Free”, which asks nothing, and the field said “Asks \
               before changes”";
    assert_eq!(about["held"], why);
    // Sent again, as after an answer that got lost: both are still there, and it still waits.
    for about in [about, server.post("/api/conversations", &new)] {
        assert_eq!((&about["held"], &about["turn"]), (&json!(why), &json!(0)));
        assert_eq!(about["shown_mode"], shown);
        assert_eq!(about["waiting"][0]["pictures"][0]["id"], picture.as_str());
    }
    assert_eq!(engine_got(&bench), Vec::<Value>::new());

    // The mode that the person chooses lets it go, with its picture.
    server.post(&format!("{path}/change"), &json!({"mode": "ask"}));
    let mut about = Value::Null;
    wait_until("the message to have gone", || {
        about = server.get(&path);
        about["turn"] == 1 && about["state"] == "ready"
    });
    assert_eq!(about["mode"]["mode"], "ask");
    assert_eq!(engine_got(&bench).len(), 1);
    assert_eq!(
        messages(&server, &own)[0]["pictures"][0]["id"],
        picture.as_str()
    );
}

#[test]
fn an_engine_that_takes_no_pictures_gets_none_and_the_person_is_told() {
    let bench = Bench::talking(&json!([[{"say": "done"}], [{"say": "done"}]]));
    let server = bench.serve();
    let picture = add(&server, &gif(5, 5));
    // Before the first session, nobody knows what the engine takes, so the message waits.
    let new = json!({"text": "Look", "pictures": [picture], "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    let mut about = Value::Null;
    wait_until("the message to be held", || {
        about = server.get(&format!("/api/conversations/{own}"));
        !about["held"].is_null()
    });
    let why = "doesn't say that it takes pictures";
    assert!(about["held"].to_string().contains(why), "{about:#}");
    assert_eq!(about["waiting"][0]["pictures"][0]["id"], picture.as_str());
    assert_eq!(
        about["harness"]["operations"]["take_pictures"]["state"],
        "cannot"
    );
    // Asking for the conversation once more tries nothing again.
    let again = server.post("/api/conversations", &new);
    assert!(!again["held"].is_null(), "{again:#}");

    // Now it is known, and no other one is taken.
    let other = add(&server, &gif(6, 6));
    let path = format!("/api/conversations/{own}/messages");
    let next = json!({"text": "And this", "pictures": [other], "key": "k2"});
    let (status, answer) = server.request("POST", &path, Some(&next));
    assert_eq!(status, 409, "{answer}");
    assert!(answer["error"].to_string().contains(why), "{answer}");
    let got = fs::read(bench.path("talk.json")).unwrap();
    let got: Value = serde_json::from_slice(&got).unwrap();
    assert_eq!(got["prompts"].as_array().map_or(0, Vec::len), 0, "{got}");
}

/// What the latest of so many failed turns says.
fn failure(server: &Server, conversation: &str, turns: usize) -> String {
    let mut errors = Vec::new();
    wait_until("the turn to fail", || {
        let path = format!("/api/conversations/{conversation}/entries");
        let entries = server.get(&path);
        let all = entries["entries"].as_array().unwrap().iter();
        let notes = all.filter(|one| one["what"] == "turn_failed");
        errors = notes
            .map(|one| one["text"].as_str().unwrap().to_owned())
            .collect();
        errors.len() == turns
    });
    wait_for(server, conversation, "ready");
    errors.pop().unwrap()
}

#[test]
fn a_turn_that_fails_says_of_a_picture_only_after_one_went_along() {
    let words = "the model is overloaded";
    let fails = json!([{"say": "takes_pictures"}, {"fail": words}]);
    let bench = Bench::talking(&json!([fails, [{"say": "takes_pictures"}], fails, fails]));
    let server = bench.serve();

    let new = json!({"text": "No picture", "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    assert_eq!(failure(&server, &own, 1), words);

    let path = format!("/api/conversations/{own}/messages");
    let picture = add(&server, &gif(5, 5));
    server.post(
        &path,
        &json!({"text": "Look", "pictures": [picture], "key": "k2"}),
    );
    wait_until("the picture to be there", || engine_got(&bench).len() == 1);
    wait_for(&server, &own, "ready");

    // A later message has none, and the engine sends the earlier one again with it.
    server.post(&path, &json!({"text": "And now?", "key": "k3"}));
    let said = failure(&server, &own, 2);
    assert!(
        said.starts_with(&format!(
            "{words}. A picture in this conversation may be the reason"
        )),
        "{said}"
    );
    assert!(
        said.ends_with("a new conversation goes on without it."),
        "{said}"
    );
}

#[test]
fn a_lost_sign_in_and_a_reached_limit_say_nothing_of_a_picture() {
    // As OpenCode 2.6.6 sends them.
    let failed = |name: &str, status: u64| {
        json!({"code": -32603, "message": "Internal error: No answer", "data":
            {"service": "session", "errorName": name, "status": status}})
    };
    let signed_out = json!({"code": -32000, "data": {},
        "message": "Authentication required: provider authentication required"});
    let errors = [
        (signed_out, false),
        (failed("provider.quota", 429), false),
        (failed("provider.budget-limit", 402), false),
        (failed("provider.invalid-request", 400), true),
    ];
    let mut turns = vec![json!([{"say": "takes_pictures"}])];
    turns.extend(errors.iter().map(|(error, _)| json!([{"fail": error}])));
    let bench = Bench::talking(&Value::Array(turns));
    let server = bench.serve();
    let new = json!({"text": "Hello", "key": "k1"});
    let own = id(&server.post("/api/conversations", &new));
    wait_for(&server, &own, "ready");
    let path = format!("/api/conversations/{own}/messages");
    let picture = add(&server, &gif(5, 5));
    // The picture goes along with the first message that fails.
    let mut pictures = vec![picture];
    for (number, (error, says)) in errors.iter().enumerate() {
        let next = json!({"text": "Look", "pictures": pictures, "key": format!("f{number}")});
        server.post(&path, &next);
        pictures.clear();
        let said = failure(&server, &own, number + 1);
        let of_the_picture = said.contains("A picture in this conversation may be the reason");
        assert_eq!(of_the_picture, *says, "{error}: {said}");
    }
}
