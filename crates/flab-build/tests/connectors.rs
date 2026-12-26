//! The code of connectors, built in a process of its own.

use std::fs;
use std::os::unix::fs::symlink;

use flab_build::Builder;

fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("secret.ts"),
        "export const secret = 'SECRET'",
    )
    .unwrap();
    for (name, text) in files {
        let path = dir.path().join("connector").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

async fn build(dir: &tempfile::TempDir, entry: &str) -> Result<(String, bool), Vec<String>> {
    let program = std::env::current_exe().unwrap();
    let places = program
        .ancestors()
        .map(|dir| dir.join("examples/build-tool"));
    let program = places.into_iter().find(|place| place.is_file());
    let builder = Builder::new(vec![program.unwrap().into()]);
    let out = tempfile::tempdir().unwrap();
    let folder = dir.path().join("connector");
    let built = builder
        .build_connector(&folder, entry, Some(out.path()))
        .await;
    built.map_err(|problems| {
        let text = |problem: flab_factory::Problem| {
            let line = problem
                .line
                .map_or(String::new(), |line| format!(":{line}"));
            format!("{}{line}: {}", problem.file.display(), problem.message)
        };
        problems.into_iter().map(text).collect::<Vec<_>>()
    })?;
    let code = fs::read_to_string(out.path().join("main.js")).unwrap();
    Ok((code, out.path().join("main.js.map").is_file()))
}

#[tokio::test]
async fn one_module_with_what_it_imports() {
    let dir = folder(&[
        (
            "main.ts",
            "import { connector } from '@forkline/flab-connector'\nimport { two } from './two.ts'\n\
             export default connector(async function* () {\n  yield { note: two }\n})\n",
        ),
        ("two.ts", "export const two: string = 'from two'\n"),
    ]);
    let (code, has_map) = build(&dir, "main.ts").await.unwrap();
    assert!(
        code.contains("from two") && code.contains("export"),
        "{code}"
    );
    assert!(code.contains("from \"@forkline/flab-connector\""), "{code}");
    assert!(has_map);
}

#[tokio::test]
async fn mistakes_with_file_and_line() {
    for (code, expected) in [
        (
            "\nimport x from 'left-pad'\nexport default x\n",
            "main.ts:2: `left-pad` is a package",
        ),
        (
            "import { list } from '@forkline/flab-tool'\nexport default list\n",
            "main.ts:1: `@forkline/flab-tool` is for a page",
        ),
        (
            "import x from '../secret.ts'\nexport default x\n",
            "main.ts:1: `../secret.ts` is outside the connector's folder",
        ),
        (
            "import './a.css'\nexport default 1\n",
            "a.css: A connector has no page",
        ),
        ("export default (\n", "main.ts:"),
    ] {
        let dir = folder(&[("main.ts", code), ("a.css", "a {}")]);
        let problems = build(&dir, "main.ts").await.unwrap_err();
        assert!(problems[0].starts_with(expected), "{problems:?}");
    }
    let dir = folder(&[]);
    fs::create_dir_all(dir.path().join("connector")).unwrap();
    symlink("../secret.ts", dir.path().join("connector/main.ts")).unwrap();
    let problems = build(&dir, "main.ts").await.unwrap_err();
    assert!(problems[0].contains("leads out"), "{problems:?}");
}

#[tokio::test]
async fn what_the_author_built_is_taken_as_it_is() {
    let built =
        "import { connector } from '@forkline/flab-connector'\nimport 'fs'\nexport default 1\n";
    let dir = folder(&[("dist/main.js", built), ("dist/main.js.map", "{}")]);
    let (code, has_map) = build(&dir, "dist/main.js").await.unwrap();
    assert_eq!(code, built);
    assert!(has_map);
    let problems = build(&dir, "dist/other.js").await.unwrap_err();
    assert!(problems[0].contains("doesn't exist"), "{problems:?}");

    let dir = folder(&[]);
    fs::create_dir_all(dir.path().join("connector/dist")).unwrap();
    symlink("../../secret.ts", dir.path().join("connector/dist/main.js")).unwrap();
    let problems = build(&dir, "dist/main.js").await.unwrap_err();
    assert!(problems[0].contains("leads out"), "{problems:?}");
}

/// What Flab's engine answers for stays an import, also a `require` of it.
#[tokio::test]
async fn the_modules_of_node_that_the_engine_has() {
    let dir = folder(&[
        (
            "main.ts",
            "import { Buffer } from 'node:buffer'\nimport { old } from './old.js'\n\
             export default [Buffer, old, process.env.NODE_ENV]\n",
        ),
        ("old.js", "export const old = require('events')\n"),
    ]);
    let (code, _) = build(&dir, "main.ts").await.unwrap();
    assert!(code.contains("from \"node:buffer\""), "{code}");
    assert!(code.contains("\"events\""), "{code}");
    assert!(code.contains("\"production\""), "{code}");
    assert!(!code.contains("process.env"), "{code}");
}
