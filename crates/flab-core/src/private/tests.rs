use std::path::PathBuf;

use super::*;

/// Made up, and put together here, so that no search takes this file for a leak.
fn token() -> String {
    ["gh", "p_", &"a1B2c3D4e5".repeat(4)].concat()
}

fn known() -> Known {
    let mut known = Known::default();
    known.value("ada-lovelace", "has a value of your connections");
    known.value("main", "has a value of your connections");
    known.value("abc", "has a value of your connections");
    known.host_of(
        "https://git.acme-corp.internal/api/v1",
        "has the name of a server",
    );
    known.host_of("https://api.github.com", "has the name of a server");
    known.value("Ada Byron", "has your name in Git");
    known
}

fn whys(path: &str, bytes: &[u8]) -> Vec<(Option<usize>, &'static str)> {
    let files = BTreeMap::from([(path.to_owned(), bytes.to_vec())]);
    let places = search_files(&files, &known());
    places.into_iter().map(|one| (one.line, one.why)).collect()
}

#[test]
fn each_kind_of_thing_is_found_with_its_line_and_never_repeated() {
    let token = token();
    for (line, part) in [
        (format!("x = \"{token}\""), "GitHub token"),
        (
            "owner: Ada-Lovelace".to_owned(),
            "value of your connections",
        ),
        (
            "see git.acme-corp.internal now".to_owned(),
            "name of a server",
        ),
        ("cwd /home/ada/work".to_owned(), "home folder"),
        ("cwd /Users/ada.b/work".to_owned(), "home folder"),
        ("by ada byron".to_owned(), "your name in Git"),
    ] {
        let found = whys("notes.md", format!("first\n{line}\n").as_bytes());
        assert_eq!(found.len(), 1, "{part}: {found:?}");
        assert_eq!(found[0].0, Some(2), "{part}");
        assert!(found[0].1.contains(part), "{part}: {}", found[0].1);
    }
    let places = search_files(
        &BTreeMap::from([("a".to_owned(), token.clone().into_bytes())]),
        &known(),
    );
    let said = format!(
        "{places:?} {} {:?}",
        serde_json::to_string(&places).unwrap(),
        known()
    );
    assert!(!said.contains(&token[4..]) && !said.contains("lovelace"));
}

#[test]
fn a_token_of_the_person_is_found_however_it_is_written() {
    // Of no known form.
    let token = ["q7Rz", "Kp2mXv9LbT4wYs6N"].concat();
    let base64 = |text: &str| base64::prelude::BASE64_STANDARD.encode(text);
    let (first, second) = token.split_at(9);
    let mut known = Known::default();
    known.token(&token, "has a token");
    for text in [
        format!("a\n\"{first}\" +\n  \"{second}\"\n"),
        format!("a\n{first}\\\n{second}\n"),
        format!("a\nq=Bearer%20{token}\n"),
        format!("a\nq: \\\"{token}\\\"\n"),
        format!("a\nq: {}\n", base64(&token)),
        format!("a\nq: {}\n", base64(&format!("robin:{token}"))),
        format!("a\nq: {}\n", base64(&format!("ab:{token}\n"))),
        format!("a\nq: {}\n", base64(&format!("{{\"a\":\"{token}\"}}"))),
    ] {
        let files = BTreeMap::from([("a.md".to_owned(), text.clone().into_bytes())]);
        let places = search_files(&files, &known);
        assert!(!places.is_empty(), "{text}");
        assert_eq!((places[0].line, places[0].why), (Some(2), "has a token"));
        assert!(!places[0].hide.is_empty(), "{text}");
    }
    let files = BTreeMap::from([("a.md".to_owned(), first.as_bytes().to_vec())]);
    assert_eq!(search_files(&files, &known), []);
}

#[test]
fn common_and_short_values_and_public_places_are_left() {
    let text = "branch main, abc, https://api.github.com/repos, /home/you/x, /home/<name>/y,\n\
                ~/work, ada-lovelaces, xada-lovelace\n";
    assert_eq!(whys("a.md", text.as_bytes()), []);
}

#[test]
fn names_of_files_and_what_is_not_text() {
    for name in [
        ".env",
        "x/.env.local",
        "key.pem",
        "id_ed25519",
        "a/credentials.json",
    ] {
        let found = whys(name, b"");
        assert!(found[0].1.contains("usually private"), "{name}: {found:?}");
    }
    assert!(
        whys("acme/ada-lovelace.md", b"")[0]
            .1
            .contains("connections")
    );
    let picture = whys("shot.png", b"\x89PNG\x00\x00");
    assert!(picture[0].1.contains("picture") && picture.len() == 1);
    // Also in what isn't text, a token is seen.
    let mut mixed = b"\x00\x01 ".to_vec();
    mixed.extend(token().bytes());
    assert_eq!(whys("data", &mixed).len(), 2);
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(token().encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    assert_eq!(whys("wide.txt", &wide)[0].0, Some(1));
    let big = vec![b'a'; 2_000_001];
    assert!(whys("big.txt", &big)[0].1.contains("too big"));
    let many = format!("{}\n", token()).repeat(100);
    assert_eq!(whys("many.txt", many.as_bytes()).len(), 21);
}

#[test]
fn a_folder_is_searched_also_in_hidden_files() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(folder.path().join("check")).unwrap();
    fs::create_dir_all(folder.path().join(".git")).unwrap();
    let answer = format!("{{\"token\": \"{}\"}}", token());
    fs::write(folder.path().join("check/answer.json"), &answer).unwrap();
    fs::write(folder.path().join(".env"), "A=b").unwrap();
    fs::write(folder.path().join(".git/config"), &answer).unwrap();
    let places = search(folder.path(), &Known::default()).unwrap();
    let files: Vec<_> = places.iter().map(|one| one.file.as_str()).collect();
    assert_eq!(files, [".env", "check/answer.json"]);
}

/// Few false alarms: what comes with Flab and its examples has none.
#[test]
fn what_comes_with_flab_has_no_alarms() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut all = Vec::new();
    for folder in [
        "connectors",
        "examples",
        "ui/tools",
        "crates/flab/templates",
    ] {
        let places = search(&root.join(folder), &Known::default()).unwrap();
        all.extend(places.into_iter().map(|one| (folder, one)));
    }
    // The one built file, which Flab can't look into and says so.
    let all: Vec<_> = all.iter().map(|(_, one)| one.file.as_str()).collect();
    assert_eq!(all, ["connector/rust/main.wasm"]);
}
