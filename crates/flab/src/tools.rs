//! Building the tools of a Flab repository, with the library that comes with this program.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use flab_build::{Builder, Library, LibraryFile};

/// The source of `@forkline/flab-tool`, in release builds. See `build.rs`.
const LIBRARY: &[LibraryFile] = include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// One build, in a process of its own. `flab` starts it and tells it what to do on stdin.
#[derive(clap::Args)]
pub struct Args {
    /// The folder `ui/tool` of Flab's source, instead of the library in this program
    #[arg(long)]
    library: Option<PathBuf>,
}

pub fn build(args: Args) -> anyhow::Result<()> {
    flab_build::build_here(library(args.library.as_deref()))
}

/// The library in `folder`, or else the one in this program, if it has one.
pub fn library(folder: Option<&Path>) -> Option<Library> {
    match folder {
        Some(folder) => Some(Library::Folder(folder.to_owned())),
        None if LIBRARY.is_empty() => None,
        None => Some(Library::BuiltIn(LIBRARY)),
    }
}

/// Starts `flab build-tool` for each build.
pub fn builder(library: Option<&Path>) -> anyhow::Result<Builder> {
    let mut command: Vec<OsString> = vec![env::current_exe()?.into(), "build-tool".into()];
    if let Some(library) = library {
        command.extend(["--library".into(), std::path::absolute(library)?.into()]);
    }
    Ok(Builder::new(command))
}

/// Another text for every other library and every other `flab`, so that an update of Flab builds
/// every tool again.
pub fn fingerprint(folder: Option<&Path>) -> anyhow::Result<String> {
    let flab = std::env::current_exe()?.metadata();
    let flab = flab.context("can't read the program of Flab itself")?;
    let built = flab.modified()?.duration_since(std::time::UNIX_EPOCH)?;
    let library = library(folder).map(|library| library.fingerprint().unwrap_or_default());
    // Without its packages it can't build anything, and says so for each tool.
    let library = library.unwrap_or_default();
    Ok(format!("{} {} {library}", flab.len(), built.as_nanos()))
}
