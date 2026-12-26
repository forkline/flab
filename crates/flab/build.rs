//! Puts the built page and tools of `ui/` into release builds, and the library that `flab` builds the
//! tools of its users with.
//!
//! Other builds don't need Node, and choose the folder with `flab serve --ui` instead. If something
//! isn't built, this only warns, and `flab` says the same when someone asks for the page. A build
//! that is meant for others sets `FLAB_REQUIRE_PAGE=1`, and then it fails.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed={REQUIRE}");
    if required() && variable("PROFILE") != "release" {
        println!("cargo::error={REQUIRE} needs a release build, only that one has the page");
    }
    let mut files = Vec::new();
    if variable("PROFILE") == "release" {
        let ui = Path::new(&variable("CARGO_MANIFEST_DIR")).join("../../ui");
        let ui = ui.canonicalize()?;
        // Cargo looks again each time while one of these is missing.
        println!("cargo::rerun-if-changed={}", ui.join("tools").display());
        let page = ui.join("shell/dist");
        println!("cargo::rerun-if-changed={}", page.display());
        built(&page, &mut files)?;
        for tool in entries(&ui.join("tools"))? {
            let manifest = tool.join("extension.yaml");
            if manifest.is_file() && built(&tool.join("dist"), &mut files)? {
                files.push(manifest);
                // What a copy of it needs. See `Interface::copy_of`.
                if tool.join("copy").is_dir() {
                    files.push(tool.join("index.html"));
                    for folder in ["src", "copy"].map(|folder| tool.join(folder)) {
                        println!("cargo::rerun-if-changed={}", folder.display());
                        add_all(&folder, &mut files)?;
                    }
                }
            }
        }
        let library = library_files(&ui.join("tool"))?;
        let of_copies = library
            .iter()
            .filter(|file| !file.starts_with(ui.join("tool/node_modules")));
        files.extend(of_copies.cloned());
        write_table("interface.rs", &files, &ui)?;
        write_table("library.rs", &library, &ui.join("tool"))
    } else {
        write_table("interface.rs", &files, Path::new(""))?;
        write_table("library.rs", &[], Path::new(""))
    }
}

const REQUIRE: &str = "FLAB_REQUIRE_PAGE";

fn required() -> bool {
    env::var_os(REQUIRE).is_some_and(|value| value == "1")
}

/// Something that a `flab` for others can't be without.
fn missing(what: &str) {
    let kind = if required() { "error" } else { "warning" };
    println!("cargo::{kind}={what}");
}

/// The source of `@forkline/flab-tool`, and its one package.
fn library_files(library: &Path) -> io::Result<Vec<PathBuf>> {
    let source = library.join("src");
    println!("cargo::rerun-if-changed={}", source.display());
    let mut files = vec![
        library.join("base.css"),
        library.join("node_modules/marked/lib/marked.esm.js"),
    ];
    for file in &files {
        println!("cargo::rerun-if-changed={}", file.display());
        if !file.is_file() {
            missing(&format!(
                "{} is missing, so this `flab` can't build tools. Run `pnpm install` in `ui` \
                 first, or use `just build`",
                file.display()
            ));
            return Ok(Vec::new());
        }
    }
    for folder in [source.clone(), source.join("blocks")] {
        files.extend(entries(&folder)?.into_iter().filter(|file| file.is_file()));
    }
    Ok(files)
}

fn write_table(table_name: &str, files: &[PathBuf], ui: &Path) -> io::Result<()> {
    let mut table = "&[\n".to_owned();
    for file in files {
        let name = file.strip_prefix(ui).expect("it was found in there");
        writeln!(table, "({name:?}, include_bytes!({file:?})),").expect("it is only text");
    }
    table += "]\n";
    fs::write(Path::new(&variable("OUT_DIR")).join(table_name), table)
}

/// Adds everything in a `dist` folder, if it was built.
fn built(dist: &Path, files: &mut Vec<PathBuf>) -> io::Result<bool> {
    if !dist.join("index.html").is_file() {
        missing(&format!(
            "{} isn't built, so this `flab` won't have it. Run `pnpm install` and `pnpm build` in \
             `ui` first, or use `just build`",
            dist.display()
        ));
        return Ok(false);
    }
    add_all(dist, files)?;
    Ok(true)
}

/// Adds every file in a folder and below.
fn add_all(folder: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in entries(&folder)? {
            if entry.is_dir() {
                folders.push(entry);
            } else {
                files.push(entry);
            }
        }
    }
    Ok(())
}

/// In the same order each time.
fn entries(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(folder)?.map(|entry| Ok(entry?.path()));
    let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    Ok(entries)
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("Cargo sets {name}"))
}
