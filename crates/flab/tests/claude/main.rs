//! Claude Code as an engine: the real `flab runner` over `flab claude-acp`, and a scripted program
//! in place of `claude`. No model is asked.

mod adding;
mod agents;
mod asking;
mod bench;
mod changes;
mod modes;
mod notes;
mod operations;
mod options;
#[path = "../program/mod.rs"]
mod program;
mod turns;
