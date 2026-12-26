//! Runs extensions that have no page, such as connectors.
//!
//! An extension and Flab talk in lines of JSON, over the input and output of its process. See
//! `docs/decisions/0072-what-an-extension-is-made-of.md#the-contract`. It asks Flab for everything that it can't do
//! itself, and Flab decides: [`Reach`] says which servers there are, and [`Secret`] keeps a token.
//!
//! [`Host`] starts the process, answers it and ends it at a limit. TypeScript runs in a process of
//! Flab's own, which calls [`run_here`], and a component of WebAssembly in one that calls
//! [`run_wasm_here`]. Both are locked before they see any of the code.

mod clean;
mod contract;
mod host;
mod network;
mod process;
mod reach;
mod recorded;
mod run;
mod sandbox;
mod secret;
mod settings;
mod source_map;
mod web;

pub use contract::{Failed, Got, RESERVED, Ran, Reason, Run, VERSION};
pub use host::{Change, Code, Finished, Host, Job, Limits, Place, Program, Trouble, WASM, Why};
pub use network::Network;
pub use reach::{Reach, filled};
pub use recorded::Recorded;
pub use run::Programs;
pub use sandbox::{Compiling, lock, lock_compiling, run_here, run_wasm_here};
pub use secret::{How, Secret, keep_memory_private};
pub use settings::Settings;
pub use source_map::SourceMap;
pub use web::Sent;
