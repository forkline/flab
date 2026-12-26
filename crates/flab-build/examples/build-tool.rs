//! One build, for the tests of this crate. `flab build-tool` is the same with Flab's own library.

use flab_build::{Library, build_here};

fn main() -> anyhow::Result<()> {
    build_here(
        std::env::args_os()
            .nth(1)
            .map(|folder| Library::Folder(folder.into())),
    )
}
