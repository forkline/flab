//! Claude Code, which speaks ACP through Flab's own adapter, `flab claude-acp`. See
//! `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.

use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{InitializeResponse, Meta};
use serde_json::Value;

use super::{
    CANT_DELETE, CONTINUE_SESSION, DELETE_SESSION, Description, Harness, Holder, LONGEST_NAME,
    LONGEST_VERSION, SAY_IF_WORKING, SHOW_AGENTS,
};
use crate::models::shown;

/// The command of the engine `claude` that Flab offers by itself. It names no program, because an
/// update can move Flab or Claude Code, and whatever keeps the command must still start.
pub const CLAUDE: &str = "flab:claude";
/// The name under which the adapter answers `initialize`.
const ADAPTER: &str = "flab claude-acp";
/// Under this, the adapter says about Claude Code in the answer that opens a session.
const SAYS: &str = "flab/harness";
/// As many tried versions are kept.
const MOST_VERSIONS: usize = 20;

/// Claude Code on this computer. `FLAB_CLAUDE` names another one, and none if it is empty. From the
/// `PATH`, never one that a repository brought along: a relative one, one inside `outside`, or one
/// that a package manager put there for a project.
pub fn installed_claude(outside: Option<&Path>) -> Option<PathBuf> {
    if let Some(given) = env::var_os("FLAB_CLAUDE") {
        return Some(PathBuf::from(given)).filter(|path| !path.as_os_str().is_empty());
    }
    let path = env::var_os("PATH")?;
    let mut all = env::split_paths(&path).map(|folder| folder.join("claude"));
    all.find(|one| {
        let is_program = one
            .metadata()
            .is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0);
        let for_a_project = one
            .components()
            .any(|part| part.as_os_str() == "node_modules");
        let inside = outside.is_some_and(|folder| one.starts_with(folder));
        one.is_absolute() && !for_a_project && !inside && is_program
    })
}

pub(super) struct Claude;

impl Harness for Claude {
    fn id(&self) -> Option<&'static str> {
        Some("claude")
    }

    fn answers(&self, about: &InitializeResponse) -> bool {
        let info = about.agent_info.as_ref();
        info.is_some_and(|info| info.name == ADAPTER)
    }

    fn starts(&self, command: &[String]) -> bool {
        command.first().is_some_and(|one| one == CLAUDE)
            || command.get(1).is_some_and(|one| one == "claude-acp")
    }

    /// The adapter is Flab's own, so what it can is known before it runs.
    fn known(&self) -> Description {
        let mut known = Description {
            id: self.id().map(str::to_owned),
            name: "Claude Code".to_owned(),
            mode_holder: Holder::Engine,
            ..Description::default()
        };
        known.set(CONTINUE_SESSION, Ok(()));
        known.set(DELETE_SESSION, Err(CANT_DELETE));
        let why = "Claude Code can't be asked, but Flab's adapter says when nothing works any more";
        known.set(SAY_IF_WORKING, Err(why));
        known.set(SHOW_AGENTS, Ok(()));
        known
    }

    /// The name and version there are the adapter's. Those of Claude Code come with the session.
    fn initialized(&self, _about: &InitializeResponse, _description: &mut Description) {}

    fn opened(&self, meta: Option<&Meta>, description: &mut Description) {
        let Some(said) = meta.and_then(|meta| meta.get(SAYS)) else {
            return;
        };
        let text = |value: &Value, longest| value.as_str().and_then(|text| shown(text, longest));
        if let Some(name) = text(&said["name"], LONGEST_NAME) {
            description.name = name;
        }
        description.version = text(&said["version"], LONGEST_VERSION);
        let tried = said["tried"].as_array().into_iter().flatten();
        let tried = tried.filter_map(|one| text(one, LONGEST_VERSION));
        description.tried_with(tried.take(MOST_VERSIONS).collect());
    }

    /// Only the one that Flab offers by itself is looked up. Any other command is somebody's own,
    /// with whatever it holds back or adds, so it is started as it was written, or not at all.
    fn look_up(
        &self,
        command: &[String],
        folder: &Path,
    ) -> Option<Result<(Vec<String>, PathBuf), String>> {
        matches!(command, [only] if only == CLAUDE).then(|| adapter(folder))
    }

    fn why_not_in(&self, mode: &str) -> Option<&'static str> {
        match mode {
            "bypassPermissions" => Some(
                "Claude Code asks nothing only in a session that began that way, by your own \
                 Claude Code settings",
            ),
            "auto" => Some("Claude Code doesn't have this mode with the model that it uses now"),
            _ => None,
        }
    }

    fn tool_names(&self) -> Option<(&'static str, &'static str)> {
        Some(("mcp__", "__"))
    }
}

/// The command of the adapter over the `claude` that is installed now, and that program.
fn adapter(folder: &Path) -> Result<(Vec<String>, PathBuf), String> {
    let claude = installed_claude(Some(folder)).ok_or("there is no `claude` on the PATH")?;
    let flab = env::current_exe().map_err(|error| format!("Flab doesn't find itself: {error}"))?;
    let flab = flab.to_str().ok_or("the path of Flab isn't text")?;
    let program = claude.to_str().ok_or("the path of `claude` isn't text")?;
    let command = [flab, "claude-acp", "--claude", program].map(str::to_owned);
    Ok((command.to_vec(), claude))
}
