use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use flab_factory::Problem;
use rustix::process::{Resource, Rlimit, setrlimit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::files::{copy_dist, copy_module};
use crate::{Library, MAIN, Way, bundle, problem, way};

const LONGEST: Duration = Duration::from_secs(10);
/// In bytes. Only Linux keeps to it.
const MEMORY: u64 = 1 << 30;
/// In seconds of work on all cores, if nobody is there any more to stop it.
const WORK: u64 = 60;
const THREADS: &str = "4";
/// Of the list of problems.
const LONGEST_REPLY: u64 = 1 << 20;

/// Builds tools, each in a process of its own. So neither endless work nor a crash reaches Flab.
#[derive(Clone, Debug)]
pub struct Builder {
    /// Starts a process that calls [`build_here`].
    command: Vec<OsString>,
    longest: Duration,
}

#[derive(Debug, Serialize, Deserialize)]
struct Job {
    folder: PathBuf,
    title: String,
    /// For a tool without code: what the library needs to show it.
    #[serde(default)]
    panel: Option<Value>,
    /// The file of a connector, instead of a tool.
    #[serde(default)]
    connector: Option<String>,
    /// An empty folder for the page. Without one, only looks for mistakes.
    out: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Reply {
    problems: Vec<Problem>,
}

impl Builder {
    pub fn new(command: Vec<OsString>) -> Self {
        Self {
            command,
            longest: LONGEST,
        }
    }

    /// Another limit than the ten seconds that a build may take.
    pub fn with_longest(self, longest: Duration) -> Self {
        Self { longest, ..self }
    }

    /// Makes the page of the tool in `folder` in the empty folder `out`. The files in the problems
    /// are named from `folder`.
    pub async fn build(
        &self,
        folder: &Path,
        title: &str,
        out: Option<&Path>,
    ) -> Result<(), Vec<Problem>> {
        match way(folder).map_err(|problem| vec![problem])? {
            Way::Main => self.bundle(folder, title, None, None, out).await,
            Way::Dist => {
                let folder = folder.to_owned();
                let out = out.map(Path::to_owned);
                let copied = tokio::task::spawn_blocking(move || match out {
                    Some(out) => copy_dist(&folder, &out),
                    None => Ok(()),
                });
                let copied = copied
                    .await
                    .unwrap_or_else(|error| Err(broken(&error.to_string())));
                copied.map_err(|problem| vec![problem])
            }
        }
    }

    /// Makes the page of a panel, which has no code. `panel` is what `panel()` in the library gets.
    pub async fn build_panel(
        &self,
        folder: &Path,
        title: &str,
        panel: Value,
        out: &Path,
    ) -> Result<(), Vec<Problem>> {
        self.bundle(folder, title, Some(panel), None, Some(out))
            .await
    }

    /// Makes `main.js`, and `main.js.map` if there is one, of the connector in `folder` whose file is
    /// `entry`. Without `out`, only looks for mistakes. A file in `dist/` is the result of its own
    /// build, and is taken as it is.
    pub async fn build_connector(
        &self,
        folder: &Path,
        entry: &str,
        out: Option<&Path>,
    ) -> Result<(), Vec<Problem>> {
        if entry.starts_with("dist/") {
            let (folder, entry) = (folder.to_owned(), entry.to_owned());
            let out = out.map(Path::to_owned);
            let copied =
                tokio::task::spawn_blocking(move || copy_module(&folder, &entry, out.as_deref()));
            let copied = copied
                .await
                .unwrap_or_else(|error| Err(broken(&error.to_string())));
            return copied.map_err(|problem| vec![problem]);
        }
        self.bundle(folder, entry, None, Some(entry), out).await
    }

    async fn bundle(
        &self,
        folder: &Path,
        title: &str,
        panel: Option<Value>,
        connector: Option<&str>,
        out: Option<&Path>,
    ) -> Result<(), Vec<Problem>> {
        // The other process works in another folder.
        let absolute = |path: &Path| std::path::absolute(path).unwrap_or(path.to_owned());
        let job = Job {
            folder: absolute(folder),
            title: title.to_owned(),
            panel,
            connector: connector.map(str::to_owned),
            out: out.map(absolute),
        };
        match tokio::time::timeout(self.longest, self.run(&job)).await {
            Ok(Ok(problems)) if problems.is_empty() => Ok(()),
            Ok(Ok(problems)) => Err(problems),
            Ok(Err(error)) => Err(vec![broken(&error.to_string())]),
            Err(_) => Err(vec![problem(
                MAIN,
                None,
                format!(
                    "Building this tool took longer than {} seconds, so Flab stopped it.",
                    self.longest.as_secs_f32()
                ),
                "Look for very large files, or build the tool yourself into `dist/`.",
            )]),
        }
    }

    async fn run(&self, job: &Job) -> io::Result<Vec<Problem>> {
        let (program, args) = self.command.split_first().ok_or(io::ErrorKind::NotFound)?;
        let mut child = Command::new(program)
            .args(args)
            // Nothing about this machine or its user is needed, so nothing is passed on.
            .env_clear()
            .env("RAYON_NUM_THREADS", THREADS)
            // Not in a folder that a person works in.
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Through the handle of this one process, when it took too long and this is dropped.
            .kill_on_drop(true)
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            // If it ended before reading this, its exit says more.
            let _ = stdin.write_all(&serde_json::to_vec(job)?).await;
        }
        let (mut reply, mut complaint) = (Vec::new(), Vec::new());
        let stdout = child.stdout.take().expect("it was asked for");
        let stderr = child.stderr.take().expect("it was asked for");
        let (mut stdout, mut stderr) = (stdout.take(LONGEST_REPLY), stderr.take(LONGEST_REPLY));
        tokio::try_join!(
            stdout.read_to_end(&mut reply),
            stderr.read_to_end(&mut complaint)
        )?;
        drop((stdout, stderr));
        let status = child.wait().await?;
        match serde_json::from_slice::<Reply>(&reply) {
            Ok(reply) if status.success() => Ok(reply.problems),
            _ => {
                let complaint = String::from_utf8_lossy(&complaint);
                let first = complaint.lines().find(|line| !line.trim().is_empty());
                Err(io::Error::other(match first {
                    Some(line) => format!("{status}, {}", line.trim()),
                    None => status.to_string(),
                }))
            }
        }
    }
}

fn broken(why: &str) -> Problem {
    problem(
        MAIN,
        None,
        format!("Flab's builder ended without a result ({why})."),
        "It may have run out of memory or met code that it can't read. Undo your last change to see \
         which code it is.",
    )
}

/// The process of one build: reads a job from stdin, writes the page, and tells the problems on
/// stdout.
pub fn build_here(library: Option<Library>) -> anyhow::Result<()> {
    let both = |limit| Rlimit {
        current: Some(limit),
        maximum: Some(limit),
    };
    // Where the system can't do this, the time limit is still there.
    let _ = setrlimit(Resource::Data, both(MEMORY));
    let _ = setrlimit(Resource::Cpu, both(WORK));
    // A crash is expected, and nothing of it is kept.
    let _ = setrlimit(Resource::Core, both(0));

    let mut job = String::new();
    io::stdin().read_to_string(&mut job)?;
    let job: Job = serde_json::from_str(&job)?;
    if library.is_none() && job.connector.is_none() && job.out.is_some() {
        return reply(vec![problem(
            MAIN,
            None,
            "This `flab` can't build tools, because it was built without its library.",
            "Build it with `just build`, or choose the `ui` folder of Flab's source with `--ui`.",
        )]);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()?;
    let built = runtime.block_on(bundle::bundle(
        &job.folder,
        &job.title,
        job.panel,
        library,
        job.connector.as_deref(),
    ));
    let problems = match (built, &job.out) {
        (Ok(files), Some(out)) => {
            for (name, bytes) in files {
                fs::write(out.join(name), bytes)?;
            }
            Vec::new()
        }
        (Ok(_), None) => Vec::new(),
        (Err(problems), _) => problems,
    };
    reply(problems)
}

fn reply(problems: Vec<Problem>) -> anyhow::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &Reply { problems })?;
    out.flush()?;
    Ok(())
}
