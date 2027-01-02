//! Claude Code, which speaks ACP through Flab's own adapter, `flab claude-acp`. See
//! `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.

use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::{InitializeResponse, Meta};
use flab_claude::{
    CONTEXT_FOLLOWS, CONTEXT_MARK, CONTEXT_OF_SESSION, LIMIT, STEER, STOP_AGENT as STOP_ONE,
};
use jiff::Timestamp;
use serde_json::{Value, json};

use super::{
    ADD_TO_TURN, BuiltIn, CANT_DELETE, CONTINUE_SESSION, Check, Checking, DELETE_SESSION,
    Description, Harness, Holder, Installed, LONGEST_NAME, LONGEST_VERSION, Limit, ListSwitch,
    RepositoryFiles, SAY_IF_WORKING, SHOW_AGENTS, STOP_AGENT, TAKE_BACK_ADDED, TAKE_PICTURES,
    TELL_LIMITS, TELL_SUMMARIES, Theirs,
};
use crate::models::{ForPerson, shown};
use crate::record::Mode;
use crate::talk::ContextUse;

/// The command of the engine `claude` that Flab offers by itself. It names no program, because an
/// update can move Flab or Claude Code, and whatever keeps the command must still start.
pub const CLAUDE: &str = "flab:claude";
/// The name under which the adapter answers `initialize`.
const ADAPTER: &str = "flab claude-acp";
/// Under this, the adapter says about Claude Code in the answer that opens a session.
const SAYS: &str = "flab/harness";
/// As many tried versions are kept.
const MOST_VERSIONS: usize = 20;
/// Its own program.
const PROGRAM: &str = "claude";
/// With `1`, every model has the tools for a list of tasks. See
/// `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.
const LIST_TOOLS: &str = "CLAUDE_CODE_ENABLE_TODO_TOOLS";
/// With `0`, those are `TodoWrite`, with the whole list each time, which the adapter reads.
const SINGLE_TASKS: &str = "CLAUDE_CODE_ENABLE_TASKS";

/// Claude Code on this computer. `FLAB_CLAUDE` names another one, and none if it is empty. From the
/// `PATH`, never one that a repository brought along: a relative one, one inside `outside`, or one
/// that a package manager put there for a project.
pub fn installed_claude(outside: Option<&Path>) -> Option<PathBuf> {
    if let Some(given) = env::var_os("FLAB_CLAUDE") {
        return Some(PathBuf::from(given)).filter(|path| !path.as_os_str().is_empty());
    }
    let path = env::var_os("PATH")?;
    let mut all = env::split_paths(&path).map(|folder| folder.join(PROGRAM));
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
        known.set(TAKE_PICTURES, Ok(()));
        known.set(TELL_SUMMARIES, Ok(()));
        // It names a limit only for a subscription. With an API key there are only the words of the
        // error.
        known.set(TELL_LIMITS, Ok(()));
        known.set(ADD_TO_TURN, Ok(()));
        known.set(TAKE_BACK_ADDED, Ok(()));
        known.set(STOP_AGENT, Ok(()));
        known
    }

    fn steering(&self) -> Option<&'static str> {
        Some(STEER)
    }

    fn stopping_agent(&self, session: &str, agent: &str) -> Option<(&'static str, Value)> {
        Some((STOP_ONE, json!({"sessionId": session, "agentId": agent})))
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

    /// What the adapter says in the error of a prompt that ran into a limit.
    fn limit_in(&self, error: &acp::Error) -> Option<Limit> {
        let said = error.data.as_ref()?.get(LIMIT)?;
        let seconds = said["resetsAt"].as_i64();
        let until = seconds.and_then(|at| Timestamp::from_second(at).ok());
        Some(Limit::until(until))
    }

    /// Two variables, which `claude` gets from the adapter. One that the person set stays, and so
    /// does what the `env` of their settings says, which counts over both.
    fn list_of_tasks(&self, theirs: Theirs) -> Option<ListSwitch> {
        let set = |name| theirs(name).map(|value| value.to_string_lossy().to_ascii_lowercase());
        let (tools, single) = (set(LIST_TOOLS), set(SINGLE_TASKS));
        let is_one_of = |value: &Option<String>, all: [&str; 4]| {
            value.as_deref().map(|value| all.contains(&value))
        };
        let gives = if is_one_of(&tools, ["1", "true", "yes", "on"]) == Some(false) {
            Err("your CLAUDE_CODE_ENABLE_TODO_TOOLS keeps its list of tasks off")
        } else if is_one_of(&single, ["0", "false", "no", "off"]) == Some(false) {
            Err(
                "your CLAUDE_CODE_ENABLE_TASKS has it change one task at a time, which Flab \
                 doesn’t show",
            )
        } else {
            Ok(())
        };
        let open = [(LIST_TOOLS, tools, "1"), (SINGLE_TASKS, single, "0")].into_iter();
        let open = open.filter(|(_, theirs, _)| theirs.is_none());
        Some(ListSwitch {
            of: self.id(),
            variables: open
                .map(|(name, _, ours)| (name, ours.to_owned()))
                .collect(),
            gives,
        })
    }

    /// Only what the adapter marks as said of the session counts. Without a mark, a record is from
    /// a time when the adapter gave the window of a model for the size, which can be larger. The
    /// update that only has the cost says that the context comes after it.
    fn context_in(&self, update: &Value) -> Option<Option<ContextUse>> {
        if update["sessionUpdate"] != "usage_update" {
            return None;
        }
        match update["_meta"][CONTEXT_MARK].as_str() {
            Some(CONTEXT_OF_SESSION) => Some(ContextUse::said(update)),
            Some(CONTEXT_FOLLOWS) => None,
            _ => Some(None),
        }
    }

    /// Without the one that only some models have.
    fn before_it_is_heard(&self) -> ForPerson {
        let modes: Vec<Mode> = flab_claude::usual_modes()
            .map(|(mode, name, does, asks)| Mode {
                mode: mode.to_owned(),
                name: Some(name.to_owned()),
                description: does.map(str::to_owned),
                asks: asks.map(str::to_owned),
                paid: false,
            })
            .collect();
        let free = modes
            .iter()
            .find(|one| one.asks.as_deref() == Some("never"));
        ForPerson {
            mode: free.cloned(),
            modes,
        }
    }

    fn has_full_access(&self) -> bool {
        true
    }

    fn why_not_in(&self, mode: &str) -> Option<&'static str> {
        match mode {
            "bypassPermissions" => Some(
                "Claude Code has full access only in a conversation that you began on Flab's page, \
                 not as root, and not if its settings switch that off",
            ),
            "auto" => Some("Claude Code doesn't have this mode with the model that it uses now"),
            _ => None,
        }
    }

    fn tool_names(&self) -> Option<(&'static str, &'static str)> {
        Some(("mcp__", "__"))
    }

    fn number(&self, tool: &str, field: &str, value: u64) -> Option<String> {
        match (tool, field) {
            ("Bash", "timeout") => super::waits(value),
            ("Read", _) => super::reads(field, value),
            _ => None,
        }
    }

    /// The `claude` that the adapter runs, and not the adapter.
    fn program(&self, command: &[String]) -> Option<String> {
        if command.first().is_some_and(|one| one == CLAUDE) {
            return Some(installed_claude(None).map_or_else(
                // With an empty `FLAB_CLAUDE`, none counts, whatever is on the PATH.
                || PROGRAM.to_owned(),
                |found| found.to_string_lossy().into_owned(),
            ));
        }
        let at = command.iter().position(|one| one == "--claude");
        let program = at.and_then(|at| command.get(at + 1));
        Some(program.map_or(PROGRAM, String::as_str).to_owned())
    }

    fn missing(&self, command: &[String]) -> Option<String> {
        if command.first().is_some_and(|one| one == CLAUDE) {
            let found = installed_claude(None).filter(|path| path.is_file());
            return found.is_none().then(|| PROGRAM.to_owned());
        }
        let program = self.program(command);
        program.filter(|program| !super::is_there(program))
    }

    fn may_do(&self) -> &'static str {
        "Runs with your user account. It can read and write what you can, also outside the folder \
         of the work. What it asks you first is set by Claude Code, and by Flab’s question in a \
         conversation."
    }

    fn install(&self) -> Option<&'static str> {
        Some("Install it from https://claude.com/product/claude-code and sign in, then look again.")
    }

    fn instructions(&self) -> &'static [&'static str] {
        &["CLAUDE.md", "CLAUDE.local.md", ".claude", ".mcp.json"]
    }

    /// The adapter counts what a session cost, for a runner that starts again.
    fn wrote(&self, name: &str, content: &[u8], sessions: &[String]) -> bool {
        let of_one = sessions
            .iter()
            .any(|one| name == flab_claude::tally_file(one));
        of_one && flab_claude::is_tally(content)
    }

    fn repository_files(&self) -> Option<RepositoryFiles> {
        Some(RepositoryFiles {
            names: &flab_claude::REPOSITORY_FILES,
            in_folder: flab_claude::starts_in,
            in_file: flab_claude::starts,
        })
    }

    fn check(&self, command: &[String], folder: &Path) -> Option<Checking> {
        let program = self.program(command)?;
        let folder = folder.to_owned();
        let name = self.known().name;
        Some(Box::pin(async move {
            let about = flab_claude::about(program.as_ref(), &folder).await;
            Check::new(name, PROGRAM, about.version, about.tried, about.signed_in)
        }))
    }

    /// Only while it is installed, because Flab didn't bring it.
    fn built_in(&self) -> Option<BuiltIn> {
        Some(BuiltIn {
            name: "claude",
            command: &[CLAUDE],
            rank: 1,
            only_installed: Some(Installed {
                program: PROGRAM,
                is_there: || installed_claude(None).is_some(),
            }),
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Trial, scripted};

    async fn checked(body: &str) -> Check {
        let folder = tempfile::tempdir().unwrap();
        let program = scripted(folder.path(), "claude", body);
        let command = ["flab", "claude-acp", "--claude", &program].map(str::to_owned);
        Claude.check(&command, folder.path()).unwrap().await
    }

    #[test]
    fn its_list_of_tasks_is_switched_on_where_the_person_left_it_open() {
        type Variables<'a> = &'a [(&'a str, &'a str)];
        let ours = [(LIST_TOOLS, "1"), (SINGLE_TASKS, "0")];
        let all: [(Variables, Variables, bool); 6] = [
            (&[], &ours, true),
            (&[(LIST_TOOLS, "1")], &ours[1..], true),
            (&[(SINGLE_TASKS, "false")], &ours[..1], true),
            (&[(LIST_TOOLS, "0")], &ours[1..], false),
            (&[(SINGLE_TASKS, "1")], &ours[..1], false),
            (&[(LIST_TOOLS, ""), (SINGLE_TASKS, "0")], &[], false),
        ];
        for (theirs, added, gives) in all {
            let read = |name: &str| {
                let one = theirs.iter().find(|(one, _)| *one == name);
                one.map(|(_, value)| std::ffi::OsString::from(value))
            };
            let switch = Claude.list_of_tasks(&read).unwrap();
            let variables = switch.variables.iter();
            let variables: Vec<_> = variables.map(|(name, value)| (*name, &**value)).collect();
            assert_eq!(
                (&*variables, switch.gives.is_ok()),
                (added, gives),
                "{theirs:?}"
            );
        }
    }

    #[tokio::test]
    async fn claude_says_its_version_and_whether_somebody_is_signed_in() {
        let answers = |version: &str, code: u8| {
            format!("case \"$1\" in --version) echo '{version}';; auth) exit {code};; esac")
        };
        for (code, signed_in) in [(0, Some(true)), (1, Some(false)), (2, None)] {
            let check = checked(&answers("2.1.358 (Claude Code)", code)).await;
            assert_eq!(check.version.as_deref(), Some("2.1.358"));
            assert_eq!(check.tried.state, Trial::Tried);
            assert_eq!(check.signed_in, signed_in, "exit code {code}");
        }
        let strange = checked(&answers("9\u{1b}[1m\u{202e}0", 0)).await;
        assert_eq!(strange.version.as_deref(), Some("9 [1m0"));
        assert_eq!(strange.tried.state, Trial::Other);
        let failed = checked("echo 'cannot run'; exit 3").await;
        assert_eq!((failed.version, failed.signed_in), (None, None));
        assert_eq!(failed.tried.state, Trial::Unknown);
    }
}
