//! How the programs of Flab on one computer find each other, through Flab's data folder: which ports
//! Flab is served on, and the one desktop app that shows it.
//!
//! It is small, because `flab-app` has it too, and that is only a window. See
//! `docs/decisions/0108-the-desktop-app.md`.

pub mod app;
pub mod serving;
