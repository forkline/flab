use std::fs;

use super::*;

fn read(content: &str) -> ReadProductNote {
    read_note(content, Path::new("note.md"))
}

/// The lines and the messages of what is wrong.
fn said(problems: &[Problem]) -> Vec<(Option<usize>, &str)> {
    let said = problems.iter();
    said.map(|problem| (problem.line, problem.message.as_str()))
        .collect()
}

fn is_valid(content: &str) -> bool {
    let read = read(content);
    read.mistakes.is_empty() && read.warnings.is_empty()
}

#[test]
fn reads_every_field() {
    let hash = "4f1c2ab9d0e35c7a1b8f6e2d4c9a0b1e7f3d5a68";
    let content = format!(
        "---\ntitle: Round once\nabout: [src/receipt.rs, src/tax/**]\n\
         from: [https://github.com/acme/shop/pull/7, github.com/acme/shop@4f1c2ab]\n\
         confirmed: {{ github.com/acme/shop: {hash} }}\nquestion: Where do we round?\n\
         options: [Each line, The total]\nanswer: The total\n---\n\nBecause of cents.\n"
    );
    let ReadProductNote {
        note,
        mistakes,
        warnings,
    } = read(&content);
    assert_eq!((said(&mistakes), said(&warnings)), (vec![], vec![]));
    assert_eq!(note.title.as_deref(), Some("Round once"));
    assert_eq!(note.about, ["src/receipt.rs", "src/tax/**"]);
    assert_eq!(note.from.len(), 2);
    assert_eq!(
        note.confirmed,
        [("github.com/acme/shop".to_owned(), hash.to_owned())]
    );
    assert_eq!(note.options, ["Each line", "The total"]);
    assert_eq!(note.answer.as_deref(), Some("The total"));
    assert_eq!(note.text, "\nBecause of cents.\n");
}

#[test]
fn a_plain_file_is_a_note_also_from_windows() {
    let plain = read("# Money\n\nAlways in cents.\n");
    assert_eq!(plain.note.text, "# Money\n\nAlways in cents.\n");
    assert_eq!(plain.note.title_or("money"), "money");
    assert!(plain.mistakes.is_empty());
    let windows = read("\u{feff}---\r\ntitle: Money\r\n---\r\nIn cents.\r\n");
    assert_eq!(windows.note.title.as_deref(), Some("Money"));
    assert!(windows.mistakes.is_empty(), "{:?}", windows.mistakes);
    assert!(is_valid("---\n---\ntext\n"));
    assert!(is_valid(""));
}

#[test]
fn an_unknown_field_only_warns_and_the_rest_is_read() {
    let read = read("---\ntags:\n  - a\naliases: []\ntitel: Money\nabout: [src]\n---\n");
    assert!(read.mistakes.is_empty(), "{:?}", read.mistakes);
    assert_eq!(
        said(&read.warnings),
        [
            (Some(2), "Flab doesn't know the field `tags`."),
            (Some(4), "Flab doesn't know the field `aliases`."),
            (Some(5), "Flab doesn't know the field `titel`."),
        ]
    );
    assert!(read.warnings[2].fix.contains("`title`"));
    assert_eq!(read.note.about, ["src"]);
    assert_eq!(read.note.title, None);
}

#[test]
fn a_known_field_with_a_wrong_value_is_a_mistake_with_its_line() {
    for (field, line) in [
        ("title: [a]", 2),
        ("title:", 2),
        ("about: src", 2),
        ("about: [/etc/passwd]", 2),
        ("about: [../up]", 2),
        ("from: [local-run-12]", 2),
        ("from: ['https://name:secret@host.example/x']", 2),
        ("confirmed: { github.com/acme/shop: 4f1c2ab }", 2),
        ("answer: yes", 2),
        ("options: [a, b]", 2),
    ] {
        let read = read(&format!("---\n{field}\n---\n"));
        let lines: Vec<_> = read.mistakes.iter().map(|one| one.line).collect();
        assert_eq!(
            lines.first(),
            Some(&Some(line)),
            "{field}: {:?}",
            read.mistakes
        );
    }
    assert!(!read("---\ntitle: a\n").mistakes.is_empty());
    assert!(!read("---\n- a\n---\n").mistakes.is_empty());
}

#[test]
fn each_field_has_its_limit() {
    let list = |count: usize, entry: &str| {
        let entries: Vec<_> = (0..count).map(|at| format!("{entry}{at}")).collect();
        format!("[{}]", entries.join(", "))
    };
    let long = |count: usize| "x".repeat(count);
    let with = |field: String| format!("---\nquestion: q\n{field}\n---\n");
    for (fits, too_much) in [
        (
            format!("title: {}", long(120)),
            format!("title: {}", long(121)),
        ),
        (
            format!("answer: {}", long(1_000)),
            format!("answer: {}", long(1_001)),
        ),
        (
            format!("about: {}", list(20, "a")),
            format!("about: {}", list(21, "a")),
        ),
        (
            format!("about: [{}]", long(200)),
            format!("about: [{}]", long(201)),
        ),
        (
            format!("options: {}", list(10, "a")),
            format!("options: {}", list(11, "a")),
        ),
        (
            format!("from: {}", list(20, "https://example.com/")),
            format!("from: {}", list(21, "https://example.com/")),
        ),
    ] {
        assert!(is_valid(&with(fits.clone())), "{fits}");
        assert!(
            !read(&with(too_much.clone())).mistakes.is_empty(),
            "{too_much}"
        );
    }
    assert!(is_valid(&long(LARGEST_NOTE)));
    assert_eq!(read(&long(LARGEST_NOTE + 1)).mistakes.len(), 1);
}

#[test]
fn hidden_characters_and_conflicts_are_mistakes() {
    for c in [
        '\u{200b}',
        '\u{202e}',
        '\u{ad}',
        '\u{2066}',
        '\u{e0041}',
        '\u{7}',
        '\u{feff}',
    ] {
        let read = read(&format!("a\nb{c}c\n"));
        assert_eq!(read.mistakes.len(), 1, "U+{:04X}", u32::from(c));
        assert_eq!(read.mistakes[0].line, Some(2));
    }
    // A family is one emoji with joiners.
    assert!(is_valid("👩\u{200d}👩\u{200d}👧 ❤\u{fe0f}\n\tindented\n"));
    let read = read("a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> other\n");
    let lines: Vec<_> = read.mistakes.iter().map(|one| one.line).collect();
    assert_eq!(lines, [Some(2), Some(6)]);
    assert!(is_valid("A heading\n=======\n"));
}

#[test]
fn what_looks_like_a_secret_only_warns() {
    for line in [
        format!("token ghp_{}", "a".repeat(36)),
        "-----BEGIN RSA PRIVATE KEY-----".to_owned(),
        "git clone https://me:hunter2@host.example/r".to_owned(),
    ] {
        let read = read(&line);
        assert!(read.mistakes.is_empty(), "{:?}", read.mistakes);
        assert_eq!(read.warnings.len(), 1, "{line}");
    }
    assert!(is_valid(
        "Use `sk-` as a prefix, and ask-me-about-it. https://example.com/a\n"
    ));
}

#[test]
fn a_pattern_covers_paths() {
    for (pattern, path) in [
        ("src/tax.rs", "src/tax.rs"),
        ("src", "src/tax/rate.rs"),
        ("src/", "src/tax.rs"),
        ("src/*.rs", "src/tax.rs"),
        ("src/ta?.rs", "src/tax.rs"),
        ("src/**", "src/a/b/c.rs"),
        ("**/rate.rs", "rate.rs"),
        ("**/rate.rs", "a/b/rate.rs"),
        ("src/**/rate.rs", "src/rate.rs"),
        ("a*a*a*b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaab"),
    ] {
        assert!(matches_path(pattern, path), "{pattern} {path}");
    }
    for (pattern, path) in [
        ("src/tax.rs", "src/tax.rs.bak"),
        ("src/tax", "src/taxes/rate.rs"),
        ("Src/tax.rs", "src/tax.rs"),
        ("src/*.rs", "src/tax/rate.rs"),
        ("*.rs", "src/tax.rs"),
        (
            "a*a*a*a*a*a*a*b",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
    ] {
        assert!(!matches_path(pattern, path), "{pattern} {path}");
    }
    // Trying each way to share the folders out would take years.
    let (pattern, path) = ("**/a/".repeat(30) + "b", vec!["a"; 60].join("/"));
    assert!(!matches_path(&pattern, &path));
    assert!(matches_path(&pattern, &format!("{path}/b")));
}

/// YAML can write a character with other ones, which the lines of the file don't show.
#[test]
fn a_character_that_yaml_spells_out_is_seen_too() {
    for fields in [
        r#"title: "a\u202Eb""#,
        r#"title: "a\rb""#,
        r#"title: "a\u2028b""#,
        r#"about: ["src/\u200Ba.rs"]"#,
        r#"about: ["a\r\tb"]"#,
        "question: Why?\noptions: [\"a\\rb\"]",
        r#"question: "a\U000E0041b""#,
        "question: Why?\nanswer: \"a\\u202Eb\"",
    ] {
        let read = read_note(&format!("---\n{fields}\n---\n"), Path::new("a.md"));
        let line = 1 + fields.lines().count();
        assert_eq!(said(&read.mistakes)[0].0, Some(line), "{fields}");
        assert_eq!(read.mistakes.len(), 1, "{fields}: {:?}", read.mistakes);
    }
    let fine = "---\ntitle: \"\\u00E9 👩\\u200D🔬\"\nquestion: \"a\\n\\tb\"\n---\n";
    assert!(read_note(fine, Path::new("a.md")).mistakes.is_empty());
}

#[test]
fn an_entry_can_name_one_of_the_repositories() {
    let both = ["github.com/acme/shop", "github.com/acme/web"].map(str::to_owned);
    let [shop, web] = [&both[0], &both[1]];
    assert_eq!(about_in("src/**", &both, shop), Some("src/**"));
    assert_eq!(about_in("github.com/acme/web:src", &both, web), Some("src"));
    assert_eq!(about_in("github.com/acme/web:src", &both, shop), None);
    // A colon in the name of a file.
    assert_eq!(about_in("a:b.txt", &both, shop), Some("a:b.txt"));
}

#[test]
fn check_reads_the_notes_of_each_product() {
    let flab = tempfile::tempdir().unwrap();
    let product = flab.path().join("products/shop");
    let notes = product.join("notes");
    fs::create_dir_all(&notes).unwrap();
    fs::write(
        product.join("product.yaml"),
        "name: shop\nrepositories: [github.com/acme/shop]\n",
    )
    .unwrap();
    fs::write(notes.join("good.md"), "In cents.\n").unwrap();
    fs::write(notes.join("tagged.md"), "---\ntags: [a]\n---\n").unwrap();
    fs::write(notes.join("bad.md"), "---\nabout: x\n---\n").unwrap();
    fs::write(notes.join("not a name.md"), "text").unwrap();
    fs::write(notes.join("readme.txt"), "not a note").unwrap();
    std::os::unix::fs::symlink("good.md", notes.join("link.md")).unwrap();
    let report = crate::check(flab.path());
    assert_eq!(report.product_notes, 5);
    let mut wrong: Vec<_> = report
        .problems
        .iter()
        .map(|one| one.file.file_name().unwrap().to_str().unwrap())
        .collect();
    wrong.sort();
    assert_eq!(wrong, ["bad.md", "link.md", "not a name.md"]);
    assert_eq!(report.notes.len(), 1);

    for at in 0..MOST_NOTES {
        fs::write(notes.join(format!("n{at:04}.md")), "x").unwrap();
    }
    let report = crate::check(flab.path());
    assert_eq!(report.product_notes, MOST_NOTES);
    assert!(
        report
            .problems
            .iter()
            .any(|one| one.message.contains("reads the first 500"))
    );
}

#[test]
fn writes_what_reads_the_same_and_keeps_what_it_does_not_know() {
    let wanted = WrittenProductNote {
        title: "Round: \"once\" # really".to_owned(),
        about: vec!["src/**".to_owned(), "*.rs".to_owned(), " ".to_owned()],
        question: "Where?\nAnd when?".to_owned(),
        options: vec!["- a".to_owned(), "[b]".to_owned()],
        answer: "null".to_owned(),
        text: "\n---\ntext".to_owned(),
        ..Default::default()
    };
    let written = write_note(None, &wanted).unwrap();
    let read = read_note(&written, Path::new("n.md"));
    assert_eq!(read.mistakes, []);
    assert_eq!(read.note.title.as_deref(), Some(wanted.title.as_str()));
    assert_eq!(read.note.about, ["src/**", "*.rs"]);
    assert_eq!(read.note.options, wanted.options);
    assert_eq!(read.note.question.as_deref(), Some("Where?\nAnd when?"));
    assert_eq!(read.note.answer.as_deref(), Some("null"));
    assert!(read.note.text.ends_with("---\ntext\n"));

    let before = "---\r\n# Ours.\r\ntags:\r\n- x\r\nabout: [a.rs]\r\nconfirmed:\r\n  github.com/acme/shop: \
                  4f1c2ab9d0e35c7a1b8f6e2d4c9a0b1e7f3d5a68\r\n---\r\n\r\nOld.\r\n";
    let mut same = WrittenProductNote {
        about: vec!["a.rs".to_owned()],
        text: "Old.".to_owned(),
        ..Default::default()
    };
    assert_eq!(write_note(Some(before), &same).unwrap(), before);
    same.text = "New.".to_owned();
    assert_eq!(
        write_note(Some(before), &same).unwrap(),
        before.replace("Old", "New")
    );
    same.about = vec!["b.rs".to_owned()];
    let changed = write_note(Some(before), &same).unwrap();
    assert!(changed.starts_with("---\r\nabout:\r\n  - \"b.rs\"\r\n# Ours.\r\ntags:\r\n- x\r\n"));
    let read = read_note(&changed, Path::new("n.md"));
    assert_eq!(read.note.about, ["b.rs"]);
    assert_eq!(read.note.confirmed.len(), 1);

    assert!(write_note(Some("---\ntitle: x\n"), &same).is_err());
    assert_eq!(
        write_note(None, &WrittenProductNote::default()).unwrap(),
        ""
    );
}
