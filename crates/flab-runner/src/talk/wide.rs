//! How far "Allow in this conversation" goes beyond the same request. See
//! `docs/decisions/0055-where-a-conversation-works.md#what-allow-here-is-for`.
//!
//! It is never wider than what both engines offer to remember themselves, which experiment 94
//! measured. What isn't surely one of these stays with [`Same`](super::same::Same).

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::same;

/// The runner writes it down when the request comes. So a later Flab with other rules doesn't
/// change what somebody allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "covers", rename_all = "snake_case")]
pub enum Wide {
    /// Commands that begin like this, such as `cargo test`.
    Commands { begin: String },
    /// Reading files in the folder of the conversation.
    Reads,
    /// Changing files there.
    Changes,
    /// Reading addresses of this server, such as `https://docs.rs`.
    Server { address: String },
}

/// Programs of which one part does one thing, and what follows says with what. An empty list of
/// parts means that the next word is a script of the product.
const PARTS: [(&str, &[&str]); 8] = [
    (
        "cargo",
        &[
            "bench", "build", "check", "clippy", "doc", "fmt", "nextest", "run", "test",
        ],
    ),
    ("dotnet", &["build", "test"]),
    (
        "git",
        &[
            "add", "blame", "branch", "checkout", "commit", "diff", "fetch", "log", "merge",
            "pull", "push", "restore", "show", "stash", "status", "switch", "tag",
        ],
    ),
    ("go", &["build", "test", "vet"]),
    ("bun", &["test"]),
    ("npm", &["test"]),
    ("pnpm", &["test"]),
    ("yarn", &["test"]),
];

/// These start the scripts of `package.json` by name. With `run`, Yarn and Bun start any other
/// program too, such as `node`, so they aren't here.
const SCRIPTS: [&str; 2] = ["npm", "pnpm"];

/// Options that name a program to run, a file to write, another repository or a configuration, which
/// can do all of that. They count for every program, since a script can start any of them. Git and
/// npm take the beginning of one too.
const LEAD_ON: [&str; 18] = [
    "config",
    "config-env",
    "exec",
    "ext-diff",
    "extcmd",
    "globalconfig",
    "node-options",
    "open-files-in-pager",
    "output",
    "receive-pack",
    "repo",
    "script-shell",
    "strategy",
    "textconv",
    "toolexec",
    "upload-pack",
    "userconfig",
    "vettool",
];

/// More of them, for one program, with the letters that are short for one there.
struct Leads {
    programs: &'static [&'static str],
    options: &'static [&'static str],
    letters: &'static str,
}

const LEAD_ON_IN: [Leads; 4] = [
    // What comes after `--` goes to the program that has the tests, or to rustc.
    Leads {
        programs: &["cargo"],
        options: &[
            "archive-file",
            "artifact-dir",
            "binaries-metadata",
            "cargo-metadata",
            "codegen",
            "config-file",
            "config-path",
            "debugger",
            "emit",
            "extract-to",
            "logfile",
            "out-dir",
            "target-dir",
            "tool-config-file",
            "tracer",
            "user-config-file",
        ],
        letters: "CZ",
    },
    // Of MSBuild too. Any property can hold a command, and a logger is a program.
    Leads {
        programs: &["dotnet"],
        options: &[
            "a",
            "artifacts-path",
            "binarylogger",
            "bl",
            "configfile",
            "d",
            "diag",
            "distributedlogger",
            "dl",
            "e",
            "environment",
            "filelogger",
            "fileloggerparameters",
            "fl",
            "flp",
            "getresultoutputfile",
            "inputresultscaches",
            "irc",
            "l",
            "logger",
            "o",
            "orc",
            "outputresultscache",
            "p",
            "pp",
            "preprocess",
            "profileevaluation",
            "property",
            "restoreproperty",
            "results-directory",
            "rp",
            "s",
            "settings",
            "source",
            "t",
            "target",
            "targets",
            "test-adapter-path",
            "ts",
        ],
        letters: "",
    },
    // The flags for the compilers and the linker can name another one.
    Leads {
        programs: &["go"],
        options: &[
            "asmflags",
            "blockprofile",
            "coverprofile",
            "cpuprofile",
            "gccgoflags",
            "gcflags",
            "ldflags",
            "memprofile",
            "modfile",
            "mutexprofile",
            "o",
            "outputdir",
            "overlay",
            "pkgdir",
            "trace",
        ],
        letters: "",
    },
    // Of Node and Bun, and of what tests with them.
    Leads {
        programs: &["bun", "npm", "pnpm", "yarn"],
        options: &[
            "config-file",
            "coverage-dir",
            "coverage-directory",
            "define",
            "env-file",
            "env-file-if-exists",
            "eval",
            "exec-argv",
            "experimental-config-file",
            "experimental-loader",
            "global-setup",
            "global-teardown",
            "import",
            "loader",
            "out-dir",
            "out-file",
            "output-file",
            "preload",
            "reporter-outfile",
            "require",
            "setup-files",
            "setup-files-after-env",
            "shell",
            "tsconfig-override",
            "use-yarnrc",
        ],
        letters: "cer",
    },
];

impl Wide {
    /// Nothing if only the same request may be allowed. `folder` is where the engine works.
    pub fn of(request: &Value, folder: &Path) -> Option<Self> {
        let call = &request["toolCall"];
        let tool = call["name"].as_str()?.to_lowercase();
        let input = call["rawInput"].as_object()?;
        match (call["kind"].as_str()?, tool.as_str()) {
            ("execute", "bash" | "shell") => {
                let command = input.get("command")?.as_str()?;
                let is_known = is_plain_run(input, folder) && are_inside(call, folder);
                let begin = begin(command, folder).filter(|_| is_known)?;
                Some(Self::Commands { begin })
            }
            ("read", "read") => is_plain_file(call, input, folder).then_some(Self::Reads),
            ("edit", "edit" | "multiedit" | "write") => {
                is_plain_file(call, input, folder).then_some(Self::Changes)
            }
            ("fetch", "webfetch") => {
                let others = ["url", "prompt", "format", "timeout"];
                let is_known = input.keys().all(|name| others.contains(&name.as_str()));
                let address = server(input.get("url")?.as_str()?).filter(|_| is_known)?;
                Some(Self::Server { address })
            }
            _ => None,
        }
    }
}

/// Whether a path is the folder or below it, as it is written.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let full = folder.join(path);
    full.starts_with(folder)
        && full
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
}

fn are_inside(call: &Value, folder: &Path) -> bool {
    same::paths(call).is_some_and(|all| all.iter().all(|one| is_inside(Path::new(one), folder)))
}

/// Whether nothing is there but the command, words about it, and a folder that is known to be inside
/// of `folder`. Without one it is `folder` itself, where the conversation was started.
fn is_plain_run(input: &Map<String, Value>, folder: &Path) -> bool {
    input.iter().all(|(name, value)| match name.as_str() {
        "command" | "description" => value.is_string(),
        "timeout" => value.is_number(),
        "background" | "run_in_background" => value.is_boolean(),
        // The folder that the request names, with the whole path. Anything else is none that Flab
        // knows, such as `unknown` of its adapter for Claude Code.
        "cwd" => value.as_str().is_some_and(|path| {
            let path = Path::new(path);
            path.is_absolute() && is_inside(path, folder)
        }),
        // The model chose it, and it can be from the folder on. One with a colon isn't known to be.
        "workdir" => value.as_str().is_some_and(|text| {
            let path = Path::new(text);
            (path.is_absolute() || !text.contains(':')) && is_inside(path, folder)
        }),
        _ => false,
    })
}

/// Whether this is about one file inside of the folder that isn't hidden, and nothing else. A
/// hidden one can set what engines, Git and shells do, or hold secrets.
fn is_plain_file(call: &Value, input: &Map<String, Value>, folder: &Path) -> bool {
    let is_shown = |path: &String| {
        let path = Path::new(path);
        let below = path.strip_prefix(folder).unwrap_or(path);
        let mut parts = below.components();
        is_inside(path, folder)
            && !parts.any(|part| part.as_os_str().as_encoded_bytes().starts_with(b"."))
    };
    let only = |name: &String| same::is_path(name) || same::TEXTS.contains(&name.as_str());
    same::paths(call)
        .is_some_and(|paths| same::are_all(&paths, input) && paths.iter().all(is_shown))
        && input.keys().all(only)
}

/// The scheme, the name and the port of an address.
fn server(address: &str) -> Option<String> {
    let (scheme, rest) = address.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let is_plain = |one: char| one.is_ascii_alphanumeric() || ".-:".contains(one);
    let is_web = matches!(scheme, "http" | "https");
    let is_host = !host.is_empty() && host.chars().all(is_plain);
    (is_web && is_host).then(|| format!("{scheme}://{}", host.to_lowercase()))
}

/// How a command begins, such as `cargo test` or `npm run lint`. Nothing for a program that isn't
/// known, and for a command that a shell would do anything else with than start this one program.
fn begin(command: &str, folder: &Path) -> Option<String> {
    let words = words(command)?;
    let mut bare = words.iter().map_while(|word| {
        let is_name = |one: char| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '-';
        let is_bare = !word.quoted && word.text.starts_with(|one: char| one.is_ascii_lowercase());
        // The scripts of `package.json` often have a colon.
        let is_name = word
            .text
            .chars()
            .all(|one| is_name(one) || ":_".contains(one));
        (is_bare && is_name).then_some(word.text.as_str())
    });
    let (program, part) = (bare.next()?, bare.next()?);
    let begin = if part == "run" && SCRIPTS.contains(&program) {
        vec![program, part, bare.next()?]
    } else {
        let (_, parts) = PARTS.iter().find(|(name, _)| *name == program)?;
        parts.contains(&part).then(|| vec![program, part])?
    };
    let rest = &words[begin.len()..];
    let leads_on = rest
        .iter()
        .any(|word| leads_out(&word.text, folder) || leads_on(&word.text, program, part));
    (!leads_on).then(|| begin.join(" "))
}

struct Word {
    text: String,
    quoted: bool,
}

/// The words of a command, if it is only words. A sign that means something to a shell and isn't
/// in quotes makes it something else: another command, a file to write, a value or a pattern.
fn words(command: &str) -> Option<Vec<Word>> {
    let mut words = Vec::new();
    let mut now: Option<Word> = None;
    let mut signs = command.chars();
    while let Some(sign) = signs.next() {
        if sign == ' ' {
            words.extend(now.take());
            continue;
        }
        let word = now.get_or_insert(Word {
            text: String::new(),
            quoted: false,
        });
        match sign {
            '\'' | '"' => {
                word.quoted = true;
                loop {
                    match signs.next()? {
                        end if end == sign => break,
                        '$' | '`' | '\\' | '!' if sign == '"' => return None,
                        one if one.is_control() => return None,
                        one => word.text.push(one),
                    }
                }
            }
            one if one.is_alphanumeric() || "-_./:=@,+%".contains(one) => word.text.push(one),
            _ => return None,
        }
    }
    words.extend(now);
    Some(words)
}

/// The name of an option and what stands behind it. MSBuild has a colon between them.
fn parted(word: &str) -> (&str, &str) {
    word.split_once(['=', ':']).unwrap_or((word, ""))
}

/// Whether a word names another program or configuration, or has code in it.
fn leads_on(word: &str, program: &str, part: &str) -> bool {
    let says = match (program, part) {
        // It names a file with the specification of a target, and that names a linker.
        ("cargo", _) => word.ends_with(".json"),
        // A file with more options, and settings for the tests.
        ("dotnet", _) => word.starts_with('@') || word == "--",
        // `name::address` starts the program `git-remote-name`.
        ("git", "fetch" | "pull" | "push") => word.contains("::"),
        // Where a module is named, this is one that is in the command itself, or a file by its
        // address. No scheme has a case.
        ("bun" | "npm" | "pnpm" | "yarn", _) => {
            let word = word.to_lowercase();
            word.contains("data:") || word.contains("file:")
        }
        _ => false,
    };
    let (name, _) = parted(word);
    let option = name.trim_start_matches('-');
    let dashes = name.len() - option.len();
    if says || dashes == 0 || option.is_empty() {
        return says;
    }
    // Node and MSBuild take other ways to write the same, and some have parts, such as `test.trace`.
    let plain = |one: &str| one.replace(['-', '_'], "").to_lowercase();
    let more = || {
        LEAD_ON_IN
            .iter()
            .filter(|one| one.programs.contains(&program))
    };
    let has = |option: &str| {
        let mut all = LEAD_ON.iter().chain(more().flat_map(|one| one.options));
        all.any(|one| plain(one) == plain(option))
    };
    // `git merge` and `git pull` start `git-merge-name` for this one.
    let of_part = match (program, part) {
        ("git", "merge" | "pull") => "s",
        _ => "",
    };
    let has_letter = |sign| of_part.contains(sign) || more().any(|one| one.letters.contains(sign));
    option.split('.').any(has)
        // `--exe` for Git. `-c` alone is something else for each program.
        || (dashes == 2 && LEAD_ON.iter().any(|one| plain(one).starts_with(&plain(option))))
        // `-exec` for Go is one option, and `-pe` for Node are two.
        || (dashes == 1 && option.contains(has_letter))
}

/// Whether a word names a place outside of the folder.
fn leads_out(word: &str, folder: &Path) -> bool {
    let (_, named) = parted(word);
    // An option can have an address or a list as its value, with the place at the end.
    let values = word
        .match_indices(['=', ':'])
        .filter(|_| word.starts_with('-'))
        .map(|(at, _)| &word[at + 1..]);
    let (_, value) = word.split_once('=').unwrap_or_default();
    // A value can stand right behind a short option, as in `-C/etc`.
    let behind = word.strip_prefix('-').and_then(|word| {
        let mut signs = word.chars();
        signs.next().filter(|one| *one != '-')?;
        Some(signs.as_str())
    });
    [word, value, named, behind.unwrap_or_default()]
        .into_iter()
        .chain(values)
        .any(|one| {
            let path = PathBuf::from(one);
            one.starts_with('~')
                || path.components().any(|part| part == Component::ParentDir)
                // In an address, `%2e` is a dot.
                || (path.is_absolute() && (one.contains('%') || !is_inside(&path, folder)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(tool: &str, kind: &str, path: Option<&str>, input: &Value) -> Value {
        let paths: Vec<_> = path.iter().map(|path| json!({"path": path})).collect();
        json!({"toolCall": {
            "toolCallId": "1", "name": tool, "kind": kind, "locations": paths, "rawInput": input,
        }})
    }

    fn of(request: &Value) -> Option<Wide> {
        Wide::of(request, Path::new("/work"))
    }

    fn begins(command: &str) -> Option<String> {
        let input = json!({"command": command, "cwd": "/work", "description": "x"});
        match of(&request("Bash", "execute", None, &input))? {
            Wide::Commands { begin } => Some(begin),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_command_with_other_arguments_begins_the_same() {
        for (command, expected) in [
            ("cargo test", "cargo test"),
            (
                "cargo test -p a --lib -- one::two --nocapture",
                "cargo test",
            ),
            ("cargo  test 'a b; c'", "cargo test"),
            (
                "git commit -m \"Round (each) line; don't add\"",
                "git commit",
            ),
            ("git diff main..next -- src/a.rs", "git diff"),
            ("git push origin main", "git push"),
            ("git push origin main:next", "git push"),
            ("git commit -m \"Repair the file: x\"", "git commit"),
            ("git log --format=%h:%s", "git log"),
            ("npm test -- --test-reporter=spec", "npm test"),
            ("git log --oneline -n 3", "git log"),
            ("go test ./...", "go test"),
            ("npm run lint:css -- --fix", "npm run lint:css"),
            ("pnpm test /work/a.ts", "pnpm test"),
            ("pnpm test --run -t rounds --reporter=dot", "pnpm test"),
            (
                "cargo test --test runs --target x86_64-a -- a::b",
                "cargo test",
            ),
            ("cargo nextest run --profile ci", "cargo nextest"),
            ("cargo clippy --all-targets -- -D warnings", "cargo clippy"),
            ("dotnet test -c Release --no-build -v q", "dotnet test"),
            ("dotnet build a.sln --framework net8.0", "dotnet build"),
            ("go test -race -run Rounds -count=1 ./...", "go test"),
            ("git merge --no-ff -m x next", "git merge"),
            ("git commit -s -m 'Use a::b for data: x'", "git commit"),
            ("git status -s", "git status"),
            ("git push origin next:next", "git push"),
        ] {
            assert_eq!(begins(command).as_deref(), Some(expected), "{command}");
        }
    }

    /// A yes to `cargo test` must not start anything else.
    #[test]
    fn a_second_command_is_no_argument() {
        for command in [
            "cargo test; rm -rf src",
            "cargo test;rm -rf src",
            "cargo test && rm -rf src",
            "cargo test || rm -rf src",
            "cargo test & rm -rf src",
            "cargo test | sh",
            "cargo test |& sh",
            "cargo test $(rm -rf src)",
            "cargo test \"$(rm -rf src)\"",
            "cargo test `rm -rf src`",
            "cargo test \"`rm -rf src`\"",
            "cargo test <(rm -rf src)",
            "cargo test\nrm -rf src",
            "cargo test\rrm -rf src",
            "cargo test \"a\nb\"",
            "cargo test > src/a.rs",
            "cargo test 2>&1",
            "cargo test < a",
            "cargo test $HOME",
            "cargo test \"$HOME\"",
            "cargo test *",
            "cargo test {a,b}",
            "cargo test ~/a",
            "cargo test \\; rm",
            "cargo test 'a",
            "cargo test # a",
            "cargo test \"a!b\"",
            "(cargo test)",
            "{ cargo test; }",
            "! cargo test",
        ] {
            assert_eq!(begins(command), None, "{command:?}");
        }
    }

    #[test]
    fn a_program_that_runs_what_it_is_given_is_never_more_than_the_same_command() {
        for command in [
            "bash -c x",
            "bash x.sh",
            "sh -c x",
            "sh x.sh",
            "zsh -c x",
            "python -c x",
            "python3 x.py",
            "node -e x",
            "env cargo test",
            "xargs cargo test",
            "sudo cargo test",
            "nice cargo test",
            "time cargo test",
            "timeout 9 cargo test",
            "exec cargo test",
            "eval cargo test",
            "find . -delete",
            "npx vitest",
            "npm exec a",
            "npm install a",
            "pnpm dlx a",
            "make test",
            "just test",
            "docker run a",
            "kubectl delete pod",
            "rm -rf src",
            "A=1 cargo test",
            "/tmp/cargo test",
            "./cargo test",
            "'cargo' test",
            "cargo",
            "cargo install a",
            "cargo +nightly test",
            "cargo --config a test",
            "go run a.go",
            "go generate",
            "npm run",
            "npm run 'a'",
            "bun run ./a.ts",
            "bun run a.ts",
            "bun run node -e x",
            "yarn run node -e x",
            "git -c core.pager=x log",
            "git -C /etc log",
            "git rebase --exec x",
            "git bisect run x",
            "git submodule foreach x",
            "git config a b",
            "",
        ] {
            assert_eq!(begins(command), None, "{command:?}");
        }
    }

    #[test]
    fn an_option_that_names_a_program_or_leads_out_is_no_argument() {
        for command in [
            "cargo test --config target.runner=x",
            "cargo test --config=target.runner=x",
            "cargo test '--config' x",
            "cargo test --manifest-path /other/Cargo.toml",
            "cargo test --manifest-path=/other/Cargo.toml",
            "cargo test --manifest-path=../other/Cargo.toml",
            "cargo test -C/other",
            "go test -exec x",
            "go build -toolexec=x",
            "go vet -vettool=x",
            "git fetch --upload-pack x",
            "git fetch --upl=x a",
            "git push --receive-pack=x",
            "git push --exec=x",
            "git push --repo=file:///other/a",
            "git push --repo=FILE:///other/a",
            "git push --repo=file:/other/a",
            "git push --repo=file://localhost/other/a",
            "git push --repo=https://other/a",
            "git push --repo=other:a",
            "git push --rep=other:a",
            "git push --repo other:a",
            "git push file:///other/a",
            "git push file:///work/%2e%2e/other/a",
            "git log --a=file:///other/a",
            "git log --a=file:///work/%2e%2e/other/a",
            "git log --a=b:c=/other/a",
            "git diff --ext-diff",
            "git diff --output=src/a.rs",
            "git log --out x",
            "npm run a --script-shell=x",
            "npm test \"--node-options=--import=data:text/javascript,x\"",
            "npm test --node-options x",
            "npm test --node_options=x",
            "npm test --node-opt=x",
            "npm test --NODE_OPT=x",
            "npm test --userconfig a",
            "npm test --globalconfig=a",
            "npm test -- --import=./a.mjs",
            "npm run a -- --require ./a.cjs",
            "npm run a -- -r ./a.cjs",
            "npm run a -- -c a.ts",
            "pnpm run a --config.script-shell=x",
            "pnpm test --globalSetup=./a.ts",
            "pnpm test --poolOptions.forks.execArgv=--expose-gc",
            "pnpm test '--reporter=data:text/javascript,x'",
            "pnpm test '--reporter=DATA:text/javascript,x'",
            "pnpm test --outputFile.json=src/a.ts",
            "npm test -- --test-reporter=file:///other/a.mjs",
            "npm test -- --test-reporter=FILE:///other/a.mjs",
            "npm test -- --test-reporter=FILE://other/a.mjs",
            "npm test -- --test-reporter=file:/other/a.mjs",
            "npm test -- --test-reporter=file://localhost/other/a.mjs",
            "npm test -- --test-reporter=file:tmp/a.mjs",
            "npm test -- --test-reporter=file:///work/%2e%2e/other/a.mjs",
            "npm test -- file:///work/%2e%2e/other/a.mjs",
            "yarn test --use-yarnrc a",
            "bun test --preload ./a.ts",
            "bun test --env-file=a",
            "dotnet build \"-p:PreBuildEvent=x\"",
            "dotnet build -p PreBuildEvent=x",
            "dotnet build -P:a=b",
            "dotnet build /p:a=b",
            "dotnet build --property:a=b",
            "dotnet build -property:a=b",
            "dotnet build -restoreProperty:a=b",
            "dotnet build -logger:a.dll",
            "dotnet build -bl:src/a.cs",
            "dotnet build -t:Publish",
            "dotnet build @a.rsp",
            "dotnet build -o src",
            "dotnet test -s a.runsettings",
            "dotnet test --settings:a.runsettings",
            "dotnet test --test-adapter-path a",
            "dotnet test -e DOTNET_STARTUP_HOOKS=a.dll",
            "dotnet test -- RunConfiguration.TestAdaptersPaths=a",
            "go build \"-ldflags=-extld=x\"",
            "go build -overlay a.json",
            "go build -modfile=a.mod",
            "go build -o src/a.go",
            "go test -coverprofile=src/a.go",
            "go test ./... -test.trace=src/a.go",
            "cargo nextest run --debugger x",
            "cargo nextest run --tracer=x",
            "cargo nextest run --tool-config-file a:/work/a.toml",
            "cargo clippy -- -Clinker=x",
            "cargo clippy -- -C linker=x",
            "cargo build --target a.json",
            "cargo build --target-dir src",
            "cargo test -- --logfile src/a.rs",
            "git fetch x::y",
            "git merge -s x next",
            "git merge --strat=x next",
            "git merge -nsx next",
            "git pull --strategy=x",
            "git add ../a",
            "git add '~/a'",
        ] {
            assert_eq!(begins(command), None, "{command:?}");
        }
    }

    #[test]
    fn what_else_a_command_was_given_has_to_be_known_and_its_folder_inside() {
        let of = |input: Value| of(&request("shell", "execute", Some("/work"), &input));
        let begin = "cargo test".to_owned();
        let expected = Some(Wide::Commands { begin });
        for input in [
            json!({"command": "cargo test a"}),
            json!({"command": "cargo test", "workdir": "/work/sub", "timeout": 9}),
            json!({"command": "cargo test", "cwd": "/work/sub", "background": true}),
            json!({"command": "cargo test", "workdir": "sub", "cwd": "/work"}),
        ] {
            assert_eq!(of(input.clone()), expected, "{input}");
        }
        for input in [
            json!({"command": "cargo test", "cwd": "/other"}),
            json!({"command": "cargo test", "cwd": "/work/../other"}),
            json!({"command": "cargo test", "cwd": "/work2"}),
            json!({"command": "cargo test", "cwd": "unknown"}),
            json!({"command": "cargo test", "cwd": "sub"}),
            json!({"command": "cargo test", "cwd": ""}),
            json!({"command": "cargo test", "workdir": "box:/work"}),
            json!({"command": "cargo test", "workdir": "box:~/work", "cwd": "/work"}),
            json!({"command": "cargo test", "workdir": "box:work"}),
            json!({"command": "cargo test", "env": {"RUSTC_WRAPPER": "x"}}),
            json!({"command": "cargo test", "dangerouslyDisableSandbox": true}),
            json!({"command": ["cargo", "test"]}),
        ] {
            assert_eq!(of(input.clone()), None, "{input}");
        }
        let input = json!({"command": "cargo test"});
        for (tool, kind, path) in [
            ("mcp__x__shell", "execute", "/work"),
            ("shell", "other", "/work"),
            ("shell", "execute", "/etc"),
        ] {
            let request = request(tool, kind, Some(path), &input);
            assert_eq!(Wide::of(&request, Path::new("/work")), None, "{request}");
        }
    }

    #[test]
    fn a_change_counts_for_the_folder_and_not_for_what_is_hidden_or_outside() {
        let change = |tool: &str, path: &str| {
            let input = json!({"file_path": path, "content": "x"});
            of(&request(tool, "edit", Some(path), &input))
        };
        for tool in ["Write", "Edit", "write", "edit"] {
            assert_eq!(change(tool, "/work/src/a.rs"), Some(Wide::Changes));
        }
        for path in [
            "/work/.env",
            "/work/.git/hooks/pre-commit",
            "/work/.claude/settings.json",
            "/work/src/.cargo/config.toml",
            "/other/a.rs",
            "/work2/a.rs",
            "/work/../other/a.rs",
            "src/a.rs",
        ] {
            assert_eq!(change("Write", path), None, "{path}");
        }
        assert_eq!(change("mcp__x__write", "/work/a.rs"), None);
        let path = "/work/a.rs";
        for input in [
            json!({"path": "/work/a.rs", "content": "x", "then": "sh"}),
            json!({"path": "/work/b.rs", "content": "x"}),
            json!({"path": "/work/a.rs", "toFile": "/etc/hosts"}),
        ] {
            let request = request("write", "edit", Some(path), &input);
            assert_eq!(of(&request), None, "{input}");
        }
        let input = json!({"path": path, "limit": 3});
        let read = |tool, kind| of(&request(tool, kind, Some(path), &input));
        assert_eq!(read("read", "read"), Some(Wide::Reads));
        assert_eq!(read("write", "read"), None);
        for kind in ["delete", "move", "other"] {
            assert_eq!(read("write", kind), None);
        }
    }

    #[test]
    fn an_address_counts_for_its_server() {
        let fetch = |address: &str| {
            let input = json!({"url": address, "prompt": "x"});
            match of(&request("WebFetch", "fetch", None, &input))? {
                Wide::Server { address } => Some(address),
                other => panic!("{other:?}"),
            }
        };
        for address in [
            "https://docs.rs/a?b#c",
            "https://Docs.rs",
            "https://docs.rs?a",
        ] {
            assert_eq!(fetch(address).as_deref(), Some("https://docs.rs"));
        }
        let port = fetch("http://127.0.0.1:80/a");
        assert_eq!(port.as_deref(), Some("http://127.0.0.1:80"));
        for address in [
            "https://docs.rs@evil.example/a",
            "https://docs.rs\\@evil.example/a",
            "file:///etc/passwd",
            "docs.rs",
            "https://",
        ] {
            assert_eq!(fetch(address), None, "{address}");
        }
    }
}
