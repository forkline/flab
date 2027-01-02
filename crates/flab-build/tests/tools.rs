//! Real builds, each in its own process, with the library from `ui/tool`.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flab_build::Builder;
use flab_factory::Problem;
use tempfile::TempDir;

struct Bench {
    dir: TempDir,
}

impl Bench {
    /// A folder with a tool called `tool`, and things outside it that it has no right to.
    fn new(files: &[(&str, &str)]) -> Self {
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        bench.write("secret.ts", "export const secret = 'SECRET'");
        bench.write("tool/extension.yaml", "kind: tool\ntitle: T\n");
        for (path, text) in files {
            bench.write(&format!("tool/{path}"), text);
        }
        bench
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn tool(&self) -> PathBuf {
        self.dir.path().join("tool")
    }

    async fn build(&self) -> Result<Built, Vec<Problem>> {
        let out = tempfile::tempdir().unwrap();
        let (builder, tool) = (builder(), self.tool());
        builder
            .build(&tool, "A <b>title</b>", Some(out.path()))
            .await?;
        Ok(Built(out))
    }

    async fn build_panel(&self, panel: serde_json::Value) -> Built {
        let out = tempfile::tempdir().unwrap();
        let (builder, tool) = (builder(), self.tool());
        let built = builder.build_panel(&tool, "Panel", panel, out.path());
        built.await.unwrap();
        Built(out)
    }

    /// The problems of a tool that can't be built, as `file:line: message`.
    async fn problems(&self) -> Vec<String> {
        let problems = match self.build().await {
            Err(problems) => problems,
            Ok(built) => panic!("it was built: {}", built.read("main.js")),
        };
        for Problem { message, fix, .. } in &problems {
            assert!(!message.contains("SECRET"), "{message}");
            assert!(!fix.is_empty());
        }
        let text = |Problem {
                        file,
                        line,
                        message,
                        ..
                    }: &Problem| {
            let line = line.map_or(String::new(), |line| format!(":{line}"));
            format!("{}{line}: {message}", file.display())
        };
        problems.iter().map(text).collect()
    }
}

struct Built(TempDir);

impl Built {
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.path().join(file)).unwrap()
    }
}

/// The program from `examples/`, which `cargo test` builds before it runs this.
fn builder() -> Builder {
    let test = std::env::current_exe().unwrap();
    let places = test.ancestors().map(|dir| dir.join("examples/build-tool"));
    let program = places.into_iter().find(|program| program.is_file());
    let program = program.expect("build it with: cargo build -p flab-build --examples");
    Builder::new(vec![program.into(), library().into()])
}

/// Every file in a folder and below.
fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let files = paths.flat_map(|path| match path.is_dir() {
        true => files_in(&path),
        false => vec![path],
    });
    files.collect()
}

/// The real library, with a stand-in for its one package, so that no test needs `pnpm install`.
fn library() -> &'static Path {
    static LIBRARY: std::sync::OnceLock<TempDir> = std::sync::OnceLock::new();
    let made = LIBRARY.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/tool");
        let marked = dir.path().join("node_modules/marked/lib");
        fs::create_dir_all(&marked).unwrap();
        fs::write(marked.join("marked.esm.js"), "export class Lexer {}\n").unwrap();
        fs::copy(real.join("base.css"), dir.path().join("base.css")).unwrap();
        for file in files_in(&real.join("src")) {
            let target = dir.path().join(file.strip_prefix(&real).unwrap());
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(&file, target).unwrap();
        }
        dir
    });
    made.path()
}

const TWO_FILES: &[(&str, &str)] = &[
    (
        "main.ts",
        "import { connect } from '@forkline/flab-tool'\n\
         import { rows, type Row } from './parts/rows'\n\
         import './style.css'\n\
         import data from './data.json'\n\
         import logo from './logo.svg'\n\
         import notes from './notes.md'\n\
         const flab = await connect()\n\
         const first: Row = rows[0]!\n\
         document.title = first.name + data.answer + logo + notes + String(flab)\n",
    ),
    (
        "parts/rows.ts",
        "export interface Row { name: string }\n\
         export const rows: Row[] = [{ name: 'FIRST' }]\n\
         export const neverUsed = 'NEVER_USED'\n",
    ),
    ("style.css", "body { color: teal }"),
    ("data.json", "{ \"answer\": 42 }"),
    ("logo.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
    ("notes.md", "# Hello"),
];

#[tokio::test]
async fn two_files_and_the_library_become_one_page() {
    let built = Bench::new(TWO_FILES).build().await.unwrap();
    let page = built.read("index.html");
    assert!(
        page.contains("<title>A &lt;b&gt;title&lt;/b&gt;</title>"),
        "{page}"
    );
    assert!(page.contains(r#"src="./main.js""#));
    let code = built.read("main.js");
    for part in [
        "FIRST",
        "color: teal",
        "data:image/svg+xml;base64,",
        "# Hello",
        "42",
    ] {
        assert!(code.contains(part), "{part} is missing");
    }
    // The base style comes without asking for it.
    assert!(code.contains("--flab-"));
    for part in ["NEVER_USED", "interface Row", "import ", "Lexer"] {
        assert!(!code.contains(part), "{part} shouldn't be there");
    }
    let map: serde_json::Value = serde_json::from_str(&built.read("main.js.map")).unwrap();
    let sources: Vec<_> = map["sources"].as_array().unwrap().iter().collect();
    for source in [
        "main.ts",
        "parts/rows.ts",
        "@forkline/flab-tool/src/index.ts",
    ] {
        assert!(sources.contains(&&source.into()), "{sources:?}");
    }
}

/// Otherwise nobody could build their own copy of that tool.
#[tokio::test]
async fn a_tool_can_import_all_that_flabs_own_tools_import() {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/tools");
    let mut modules = BTreeSet::new();
    for tool in fs::read_dir(tools).unwrap() {
        let source = tool.unwrap().path().join("src");
        for file in files_in(&source) {
            // A font isn't text, and imports nothing.
            let text = fs::read_to_string(file).unwrap_or_default();
            let found = text.split("'@forkline/flab-tool/").skip(1);
            modules.extend(found.map(|rest| rest.split('\'').next().unwrap().to_owned()));
        }
    }
    assert!(modules.contains("answer"), "{modules:?}");
    let imports = modules.iter().enumerate().map(|(n, module)| {
        let module = format!("'@forkline/flab-tool/{module}'");
        match module.ends_with(".css'") {
            true => format!("import {module}\n"),
            false => format!("import * as m{n} from {module}\nconsole.log(m{n})\n"),
        }
    });
    let bench = Bench::new(&[("main.ts", &imports.collect::<String>())]);
    if let Err(problems) = bench.build().await {
        panic!(
            "add it to `EXPORTS` in `bundle.rs`, and to the list in `docs/extensions.md`: {problems:?}"
        );
    }
}

#[tokio::test]
async fn nothing_outside_the_folder_gets_in() {
    for (import, message) in [
        ("../secret", "`../secret` is outside the tool's folder."),
        (
            "./parts/../../secret.ts",
            "`./parts/../../secret.ts` is outside the tool's folder.",
        ),
        (
            "/etc/passwd",
            "`/etc/passwd` is a full path, and a tool can only use files in its own folder.",
        ),
        (
            "file:///etc/passwd",
            "`file:///etc/passwd` isn't a file of this tool. A tool can't load code from elsewhere.",
        ),
        (
            "https://evil.example/x.js",
            "`https://evil.example/x.js` isn't a file of this tool. A tool can't load code from elsewhere.",
        ),
        (
            "//evil.example/x.js",
            "`//evil.example/x.js` isn't a file of this tool. A tool can't load code from elsewhere.",
        ),
        (
            "node:fs",
            "`node:fs` isn't a file of this tool. A tool can't load code from elsewhere.",
        ),
        (
            "./.env",
            "`./.env` is hidden, because a name in its path begins with a dot.",
        ),
        (
            "./.git/config",
            "`./.git/config` is hidden, because a name in its path begins with a dot.",
        ),
        (
            "./link",
            "`./link` is a link that leads out of the tool's folder.",
        ),
        (
            "./link.ts",
            "`./link.ts` is a link that leads out of the tool's folder.",
        ),
        (
            "./folder/secret",
            "`./folder/secret` is a link that leads out of the tool's folder.",
        ),
        (
            "./innocent.txt",
            "`./innocent.txt` is hidden, because a name in its path begins with a dot.",
        ),
        ("./nowhere.ts", "There is no file `./nowhere.ts`."),
        (
            "svelte",
            "`svelte` is a package, and Flab doesn't install packages.",
        ),
        (
            "fs",
            "`fs` is a package, and Flab doesn't install packages.",
        ),
        (
            "@forkline/flab-tool/src/index.ts",
            "There is no `@forkline/flab-tool/src/index.ts`.",
        ),
        (
            "@forkline/flab-tool/../../../secret",
            "There is no `@forkline/flab-tool/../../../secret`.",
        ),
    ] {
        for form in [
            format!("import '{import}'"),
            format!("import * as x from \"{import}\"\nconsole.log(x)"),
            format!("console.log(await import('{import}'))"),
            format!("console.log(require('{import}'))"),
        ] {
            let bench = Bench::new(&[
                ("main.ts", &format!("// one\n{form}\n")),
                (".env", "SECRET"),
            ]);
            let tool = bench.tool();
            symlink("../secret.ts", tool.join("link.ts")).unwrap();
            symlink("..", tool.join("folder")).unwrap();
            symlink(".env", tool.join("innocent.txt")).unwrap();
            symlink("missing", tool.join("nowhere.ts")).unwrap();
            assert_eq!(
                bench.problems().await,
                [format!("main.ts:2: {message}")],
                "{form}"
            );
        }
    }
}

#[tokio::test]
async fn main_itself_can_be_no_link_to_elsewhere() {
    let bench = Bench::new(&[]);
    symlink("../secret.ts", bench.tool().join("main.ts")).unwrap();
    let expected = "main.ts: This is a link that leads out of the tool's folder.";
    assert_eq!(bench.problems().await, [expected]);
}

#[tokio::test]
async fn settings_above_the_tool_are_not_read() {
    let bench = Bench::new(&[("main.ts", "export class A { x = 1 }\nconsole.log(new A())")]);
    for file in [
        "tsconfig.json",
        "package.json",
        "tool/tsconfig.json",
        "tool/package.json",
    ] {
        bench.write(file, "this is broken {{{");
    }
    bench.build().await.unwrap();
}

#[tokio::test]
async fn mistakes_in_the_code_have_a_file_and_a_line() {
    for (files, expected) in [
        (
            vec![("main.ts", "const a = 1\nconst b = = 2\n")],
            "main.ts:2: ",
        ),
        (
            vec![("main.ts", "import './a'\n"), ("a.ts", "\n\nfunction (\n")],
            "a.ts:3: ",
        ),
        (
            vec![
                ("main.ts", "import { a } from './a'\n\nconsole.log(a)"),
                ("a.ts", "export const b = 1"),
            ],
            "main.ts:1: `a.ts` has no export called `a`.",
        ),
        (
            vec![(
                "main.ts",
                "import { tabel } from '@forkline/flab-tool'\ntabel()\n",
            )],
            "main.ts:1: ",
        ),
        (
            vec![
                ("main.ts", "import './a.json'\n"),
                ("a.json", "{\n  \"a\": 1,\n  b\n}"),
            ],
            "a.json:3: ",
        ),
        (
            vec![
                ("main.ts", "import './a.css'\n"),
                ("a.css", "\n@import 'b.css';"),
            ],
            "a.css:2: `@import` doesn't work in a tool's style.",
        ),
        (
            vec![
                ("main.ts", "import './a.css'\n"),
                ("a.css", "a { background: url(\"b.png\") }"),
            ],
            "a.css:1: `url()` can't name another file here.",
        ),
        (
            vec![
                ("main.ts", "import './a.tsx'\n"),
                ("a.tsx", "export default <a/>"),
            ],
            "a.tsx: Flab can't build this file, because it needs a framework.",
        ),
        (
            vec![("main.ts", "import './a.exe'\n"), ("a.exe", "MZ")],
            "a.exe: Flab doesn't know how to put this kind of file into a tool.",
        ),
        (
            vec![("main.ts", ""), ("index.html", "<p>")],
            "index.html: Flab makes the page for `main.ts` itself, so it wouldn't use this file.",
        ),
        (vec![], "main.ts: This file doesn't exist."),
    ] {
        let problems = Bench::new(&files).problems().await;
        println!("{problems:#?}");
        assert!(
            problems[0].starts_with(expected),
            "{problems:#?} for {files:?}"
        );
        assert_eq!(problems.len(), 1, "{problems:#?}");
    }
}

#[tokio::test]
async fn every_mistake_is_told_at_once() {
    let bench = Bench::new(&[
        (
            "main.ts",
            "import { a } from './missing'\nimport b from 'left-pad'\nimport './c'\na(b)\n",
        ),
        ("c.ts", "import '/etc/hosts'\n"),
    ]);
    let problems = bench.problems().await;
    let places: Vec<_> = problems
        .iter()
        .map(|text| text.split(": ").next().unwrap())
        .collect();
    assert_eq!(places, ["c.ts:1", "main.ts:1", "main.ts:2"]);
}

#[tokio::test]
async fn a_tool_that_is_too_large_is_refused_before_it_is_read() {
    let bench = Bench::new(&[("main.ts", "import text from './big.txt'\nconsole.log(text)")]);
    // Without anything on the disk.
    let file = fs::File::create(bench.tool().join("big.txt")).unwrap();
    file.set_len(1 << 40).unwrap();
    let problems = bench.problems().await;
    assert!(
        problems[0].starts_with("big.txt: With this file, the tool is too large."),
        "{problems:?}"
    );

    let imports: String = (0..600).map(|n| format!("import './f{n}'\n")).collect();
    let bench = Bench::new(&[("main.ts", &imports)]);
    for n in 0..600 {
        bench.write(&format!("tool/f{n}.ts"), "console.log(1)");
    }
    let problems = bench.problems().await;
    assert!(
        problems[0].contains("Flab builds at most 500 files with 5 MB"),
        "{problems:?}"
    );
}

/// `sleep` stands for a build that never ends. Flab stops it through its handle.
#[tokio::test]
async fn a_build_that_takes_too_long_is_stopped() {
    let bench = Bench::new(&[("main.ts", "")]);
    let builder = Builder::new(vec!["sleep".into(), "60".into()]);
    let builder = builder.with_longest(Duration::from_millis(200));
    let start = Instant::now();
    let problems = builder.build(&bench.tool(), "T", None).await.unwrap_err();
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(
        problems[0].message,
        "Building this tool took longer than 0.2 seconds, so Flab stopped it."
    );
}

#[tokio::test]
async fn a_builder_that_breaks_is_a_problem_like_any_other() {
    let bench = Bench::new(&[("main.ts", "")]);
    for command in [vec!["false".into()], vec!["/there/is/none".into()], vec![]] {
        let problems = Builder::new(command)
            .build(&bench.tool(), "T", None)
            .await
            .unwrap_err();
        let message = &problems[0].message;
        assert!(
            message.starts_with("Flab's builder ended without a result ("),
            "{message}"
        );
    }
    // So deep that a parser can run out of room for it.
    let deep = format!(
        "console.log({}1{})",
        "[".repeat(200_000),
        "]".repeat(200_000)
    );
    let bench = Bench::new(&[("main.ts", &deep)]);
    match bench.build().await {
        Ok(built) => assert!(built.read("main.js").contains("[[[")),
        Err(problems) => assert_eq!(problems.len(), 1, "{problems:#?}"),
    }
}

#[tokio::test]
async fn a_build_of_its_own_is_copied() {
    let bench = Bench::new(&[
        (
            "dist/index.html",
            "<script type=\"module\" src=\"./assets/a.js\"></script>",
        ),
        ("dist/assets/a.js", "1"),
        ("dist/.secret", "SECRET"),
        ("src/main.ts", "2"),
    ]);
    let built = bench.build().await.unwrap();
    assert_eq!(built.read("assets/a.js"), "1");
    assert!(!built.0.path().join(".secret").exists());
    assert!(!built.0.path().join("src").exists());

    symlink("../../secret.ts", bench.tool().join("dist/x.js")).unwrap();
    let expected = "dist/x.js: This is a link that leads out of the tool's folder.";
    assert_eq!(bench.problems().await, [expected]);
    fs::remove_file(bench.tool().join("dist/x.js")).unwrap();
    symlink(".secret", bench.tool().join("dist/x.js")).unwrap();
    let expected = "dist/x.js: This is a link to a hidden file, and Flab never serves those.";
    assert_eq!(bench.problems().await, [expected]);
    fs::remove_file(bench.tool().join("dist/x.js")).unwrap();

    bench.write(
        "tool/dist/index.html",
        "<html>\n<script src=\"/assets/a.js\"></script>",
    );
    let expected =
        "dist/index.html:2: `/assets/a.js` starts with `/`, so the browser won't find it.";
    assert_eq!(bench.problems().await, [expected]);
}

#[tokio::test]
async fn a_panel_is_a_page_without_any_code() {
    let bench = Bench::new(&[]);
    let odd = "</script>'\"\u{2028}${x}";
    let panel = serde_json::json!({
        "title": odd,
        "query": {"from": "flab/run", "where": {"__proto__": ["x"]}, "group": "state"},
        "show": {"bars": {}},
    });
    let built = bench.build_panel(panel.clone()).await;
    assert!(built.read("index.html").contains("<title>Panel</title>"));
    let code = built.read("main.js");
    // What the file says is data, and never code or HTML.
    assert!(!code.contains("</script>"));
    let read = code.replace("<\\/", "</").replace("\\u2028", "\u{2028}");
    let text = serde_json::to_string(&panel.to_string()).unwrap();
    assert!(read.contains(&format!("(JSON.parse({text}))")), "{text}");
    assert!(code.contains("Nothing here has a field"));
    // The parts of the library that no panel uses aren't in it.
    assert!(!code.contains("git diff"));
}
