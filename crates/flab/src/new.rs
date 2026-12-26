//! `flab new connector`: a folder with a connector that already passes `flab check`, to change into
//! one's own. It writes files, and starts no program and no connection. See `docs/connectors.md`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow, bail};
use flab_factory::{check_tool_name, connectors};

/// Make something new in your Flab repository
#[derive(clap::Subcommand)]
pub enum Command {
    Connector(Args),
}

/// Make a connector that passes `flab check`, in `connectors/<NAME>` of your Flab repository
#[derive(clap::Args)]
pub struct Args {
    /// The name of its folder: letters, digits, `-` and `_`
    name: String,

    #[arg(long, value_enum, default_value_t)]
    language: Language,

    /// The Flab repository, if not the one that `settings.json` names
    #[arg(long = "in", value_name = "FOLDER")]
    flab: Option<PathBuf>,
}

#[derive(Clone, Copy, Default, clap::ValueEnum)]
enum Language {
    #[default]
    Typescript,
    Rust,
}

/// A file of the folder, and what is in it.
type File = (&'static str, &'static [u8]);

macro_rules! template {
    ($path:literal) => {
        include_bytes!(concat!("../templates/connector/", $path))
    };
}

const ABOUT: &str = include_str!("../templates/connector/extension.yaml");
const RECORDED: File = ("recorded.json", template!("recorded.json"));

/// With the types and where to find them, for an editor. Flab itself needs neither.
const TYPESCRIPT: [File; 4] = [
    ("main.ts", template!("main.ts")),
    (
        "connector.d.ts",
        include_bytes!("../../flab-extension/src/sandbox/connector.d.ts"),
    ),
    ("tsconfig.json", template!("tsconfig.json")),
    RECORDED,
];

/// In this order, so that `main.wasm` is the newest, which `flab check` looks at.
const RUST: [File; 9] = [
    ("Cargo.toml", template!("rust/Cargo.toml")),
    ("build.sh", template!("rust/build.sh")),
    (".cargo/config.toml", template!("rust/.cargo/config.toml")),
    (".gitignore", template!("rust/.gitignore")),
    (
        "flab-connector/Cargo.toml",
        include_bytes!("../../flab-connector/Cargo.toml"),
    ),
    (
        "flab-connector/src/lib.rs",
        include_bytes!("../../flab-connector/src/lib.rs"),
    ),
    ("src/lib.rs", template!("rust/src/lib.rs")),
    RECORDED,
    ("main.wasm", template!("rust/main.wasm")),
];

/// `flab` is the Flab repository that was given, or the one of this machine.
pub fn run(args: &Args, flab: Option<PathBuf>) -> anyhow::Result<()> {
    let flab = flab.ok_or_else(|| {
        anyhow!(
            "Flab doesn’t know where your Flab repository is. Say it with `--in <folder>`, or write \
             `{{\"flab_repository\": \"/path/to/your/flab\"}}` into settings.json in Flab’s data \
             folder."
        )
    })?;
    if !flab.is_dir() {
        bail!(
            "there is no folder {}. Make your Flab repository first, such as with `git init`.",
            flab.display()
        );
    }
    let folder = make(&flab, &args.name, args.language)?;
    let out = io::stdout().lock();
    next(out, &folder, args.language)?;
    Ok(())
}

/// The Flab repository that `--in` names.
pub fn given(args: &Args) -> Option<PathBuf> {
    args.flab.clone()
}

fn make(flab: &Path, name: &str, language: Language) -> anyhow::Result<PathBuf> {
    let folder = flab.join("connectors").join(name);
    if let Some(problem) = check_tool_name(name, &folder) {
        let fix = problem.fix.replace("Rename the folder. ", "");
        bail!("`{name}` can’t be the name of a connector. {fix}");
    }
    if connectors(None).contains_key(name) {
        bail!(
            "Flab comes with a connector `{name}`, and yours would take its place. Choose another \
             name. To change Flab’s own, copy its folder from `connectors` of Flab’s source."
        );
    }
    let parent = flab.join("connectors");
    fs::create_dir_all(&parent).with_context(|| format!("{} can’t be made", parent.display()))?;
    // It fails if something with this name is there, so nothing is ever written over.
    match fs::create_dir(&folder) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => bail!(
            "there is already {}. Choose another name.",
            folder.display()
        ),
        made => made.with_context(|| format!("{} can’t be made", folder.display()))?,
    }
    let (main, files): (_, &[File]) = match language {
        Language::Typescript => ("main.ts", &TYPESCRIPT),
        Language::Rust => ("main.wasm", &RUST),
    };
    let about = ABOUT
        .replace("{title}", &title_of(name))
        .replace("{main}", main);
    write(&folder, "extension.yaml", about.as_bytes())?;
    for (file, content) in files {
        write(&folder, file, content)?;
    }
    if matches!(language, Language::Rust) {
        // As `build.sh` writes it: what `main.wasm` was built from.
        let built: String = files
            .iter()
            .filter(|(file, _)| crate::check::is_built_from(file))
            .map(|(file, content)| format!("{}  {file}\n", crate::check::hash_of(content)))
            .collect();
        write(&folder, crate::check::BUILT_FROM, built.as_bytes())?;
    }
    Ok(folder)
}

fn write(folder: &Path, file: &str, content: &[u8]) -> anyhow::Result<()> {
    let path = folder.join(file);
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| OpenOptions::new().write(true).create_new(true).open(&path))
        .and_then(|mut it| it.write_all(content));
    written.with_context(|| format!("{} can’t be written", path.display()))
}

/// `shop-tasks` reads as “Shop tasks”.
fn title_of(name: &str) -> String {
    let words = name.replace(['-', '_'], " ");
    let mut letters = words.trim().chars();
    let first = letters.next().map(|it| it.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// A path as it can be typed into a shell.
fn typed(path: &Path) -> String {
    let path = path.display().to_string();
    let plain = |c: char| c.is_alphanumeric() || "/._-".contains(c);
    if path.chars().all(plain) {
        path
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

fn next(mut out: impl Write, folder: &Path, language: Language) -> io::Result<()> {
    let at = typed(folder);
    writeln!(out, "Made {}. Next:\n", folder.display())?;
    writeln!(out, "  flab check {at}")?;
    match language {
        Language::Typescript => {
            writeln!(
                out,
                "\nThen change {at}/main.ts so that it asks your server, record what the server \
                 answers in recorded.json, and check again."
            )?;
        }
        Language::Rust => {
            writeln!(
                out,
                "\nThen change {at}/src/lib.rs so that it asks your server, record what the server \
                 answers in recorded.json, build and check again:\n\n  sh {at}/build.sh\n  flab \
                 check {at}\n\nThe build needs Rust from https://rustup.rs, and once:\n\n  \
                 rustup target add wasm32-unknown-unknown\n  cargo install wasm-tools --version \
                 1.264.0 --locked"
            )?;
        }
    }
    writeln!(
        out,
        "\nWhen it passes, connect it under “Connections” on Flab’s page."
    )
}
