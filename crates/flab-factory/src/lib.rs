//! Reads and validates the files of a Flab repository: factories, products, tools, workspaces,
//! connectors and connections. See `docs/factories.md` and `docs/extensions.md`.
//!
//! [`Factory::load`], [`Product::load`] and [`Tool::load`] return a definition that has passed every check, or all
//! the mistakes in it. [`check`] does the same for a whole Flab repository, without returning the
//! definitions.

mod added;
mod address;
mod adds;
mod check;
mod command;
mod connections;
mod connector;
mod draft;
mod factory;
mod fields;
mod limits;
mod note;
mod plan;
mod problem;
mod product;
mod query;
mod rewrite;
mod secret;
mod setting;
mod tool;
mod worker;
mod workspace;
mod yaml;

pub use added::{
    ADDED_FILE, AddedLine, Origin, Version, is_added_name, is_whole_hash, read_added, remove_added,
    write_added,
};
pub use address::{has_password, repository_address, same_repository};
pub use adds::{Action, Added, Installed, Kind, Registry, is_added_kind, is_event_name};
pub use check::{NOTES, Report, check, is_connector};
pub use command::Command;
pub use connections::{
    AddedConnector, Found as FoundConnector, FoundConnection, Merged, code_files, connection_file,
    connections, connectors, connectors_with, files_of, merge, parse_connection,
};
pub use connector::{
    By, Change, Connection, Connector, Offer, PROVIDED, Provided, SecretForm, Setting, Side, Write,
    check_connection_name, is_compiled,
};
pub use draft::{
    Mistake, Written, change_yaml, check_draft, lost_comments, read_draft, write_draft, write_yaml,
};
pub use factory::{
    FAILED, FINISHED, Factory, PASSED, Route, Stage, Target, Work, check_factory_text, workers_of,
};
pub use limits::{Amount, DEFAULT_VISITS, ForemanLimits, Limits, Money, ShownLimits, parse_limits};
pub use note::{
    Choosing, Chosen, LARGEST_NOTE, LONGEST_NOTE_NAME, MOST_NOTES, ProductNote, ReadProductNote,
    SAY_WHAT_TO_KEEP, WrittenProductNote, about_in, card_heading, choose_notes, is_note_name,
    matches_path, note_content, note_lines, note_names, note_text, notes_for_card, notes_for_run,
    read_note, set_confirmed, words_that_may_be_files, write_note,
};
pub use plan::{Does, Plan, PlanRoute, PlanStage, read_plan};
pub use problem::{Problem, closest};
pub use product::{
    Automation, Check, Declared, FactoryVersion, Overlap, Prepare, Product, Trigger,
};
pub use query::{
    BlockChoice, Choices, Column, FieldChoice, Group, Holds, KindChoice, MOST_ROWS, Measure, Note,
    NotePart, Only, Options, Panel, Query, RUN_STATES, Rule, Show, Since, SinceSaid, Step, choices,
    fields_of, input_of, since_field,
};
pub use secret::{hidden_in_line, is_private_name, secret_in_line};
pub use setting::{
    LONGEST_SETTING_VALUE, MOST_TOOL_SETTINGS, ToolSetting, check_setting_value,
    warning_about_value,
};
pub use tool::{KINDS, REQUESTS, TOOL_FILE, Tool, check_tool_name, hides_text, is_unseen};
pub use worker::Worker;
pub use workspace::{
    ICONS, OWN_WORKSPACES, Place, Source, WORKSPACES, Workspace, WorkspaceColumn, WorkspaceFile,
    WorkspacePanel, check_workspace_name, read_workspace, workspace_files,
};
