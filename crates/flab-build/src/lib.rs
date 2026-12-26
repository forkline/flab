//! Makes a page of a tool: from its `main.ts`, or by copying the result of its own build. The code of
//! a connector becomes one module in the same way. See `docs/decisions/0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own`.
//!
//! [`Builder`] starts a process for each build and stops it if it takes too long. That process calls
//! [`build_here`]. Nothing of the tool runs, and nothing outside its folder is read.

mod builder;
mod bundle;
mod files;
mod library;
mod node;

pub use builder::{Builder, build_here};
pub use files::{Way, way};
pub use library::{Library, LibraryFile};
pub use node::is_in_the_engine;

use flab_factory::Problem;

/// The file that Flab builds.
pub const MAIN: &str = "main.ts";

const MB: u64 = 1_000_000;
/// Files that one tool can be made of, without those it doesn't use.
const MOST_FILES: usize = 500;
const LARGEST_SOURCE: u64 = 5 * MB;
const LARGEST_RESULT: u64 = 10 * MB;
/// For the result of a build that isn't Flab's.
const MOST_BUILT_FILES: usize = 1_000;
const LARGEST_BUILT: u64 = 50 * MB;

fn problem(
    file: &str,
    line: Option<usize>,
    message: impl Into<String>,
    fix: impl Into<String>,
) -> Problem {
    Problem {
        file: file.into(),
        line,
        message: message.into(),
        fix: fix.into(),
    }
}
