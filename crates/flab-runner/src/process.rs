//! Starting and stopping processes.
//!
//! Flab only ever stops a process it started itself, through the handle it got when starting it. It
//! never signals a group and never searches for processes. So something that an engine or a check
//! left in the background can outlive it.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// Tells everything a run starts which run it belongs to.
pub const RUN_DIR: &str = "FLAB_RUN_DIR";

/// Variables that would point git at another repository, for example when Flab runs in a git hook.
/// From `git rev-parse --local-env-vars`, and two that choose other branches and attributes.
pub(crate) const GIT_VARIABLES: [&str; 17] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_ATTR_SOURCE",
];

/// Keeps programs that crash from leaving their memory in the working copy, from where it would
/// become part of the result. It counts for everything that this process starts from now on.
pub fn leave_no_core_dumps() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let Rlimit { maximum, .. } = getrlimit(Resource::Core);
    let none = Rlimit {
        current: Some(0),
        maximum,
    };
    // Lowering it is always allowed.
    let _ = setrlimit(Resource::Core, none);
}

/// A command that belongs to a run.
pub fn command(program: impl AsRef<OsStr>, run_dir: &Path, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .env("PWD", dir)
        .env(RUN_DIR, run_dir)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    for name in GIT_VARIABLES {
        command.env_remove(name);
    }
    command
}

/// A running command. Dropping it stops that command.
pub struct Process {
    child: Child,
    id: u32,
}

impl Process {
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let child = command.spawn()?;
        let id = child
            .id()
            .expect("a process that was not waited for has an id");
        Ok(Self { child, id })
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// The pipes, if the command asked for them.
    pub fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout)> {
        self.child.stdin.take().zip(self.child.stdout.take())
    }

    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait().await
    }

    /// Gives the command `grace` to exit by itself, then stops it.
    pub async fn stop(mut self, grace: Duration) -> io::Result<ExitStatus> {
        if let Ok(status) = tokio::time::timeout(grace, self.child.wait()).await {
            return status;
        }
        self.child.start_kill()?;
        self.child.wait().await
    }
}
