//! Connectors that ask Flab: those in TypeScript or WebAssembly, and programs that say `contract: 1`.
//! Flab runs them
//! through `flab-extension`, which makes their requests, keeps the token and starts their programs.
//! See `docs/decisions/0075-where-typescript-runs.md#what-needs-a-yes`.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use flab_extension::{
    Change, Code, How, Job, Limits, Program, Programs, Reach, Secret, Sent, Settings,
};
use flab_factory::{SecretForm, is_compiled};

use super::Tools;
use super::process::environment;
use crate::tickets::{Trouble, clean};

/// How to ask one connection.
#[derive(Clone, Debug)]
pub(super) struct Talk {
    pub title: String,
    /// The kind of thing that is asked for.
    pub gives: &'static str,
    /// What it asked to have back.
    pub kept: Option<String>,
    pub run: What,
    /// The files of the connector, which are in the folder that it starts in.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Without the secret ones.
    pub settings: BTreeMap<String, String>,
    /// Those of them that the person didn't write.
    pub usual: BTreeSet<String>,
    pub talks_to: Vec<String>,
    /// The setting, the file with the token, and how it is sent.
    pub secrets: Vec<Token>,
    pub changes: bool,
    /// What a person changes with this run. Without it, a run only looks.
    pub change: Option<Change>,
    /// Only what there is about the one with this id.
    pub about: Option<String>,
    /// Ids that are read one by one, if the look doesn't find them.
    pub find: Vec<String>,
    /// The programs that it starts, each with how to install it.
    pub runs: Vec<(String, String)>,
    pub seconds: u64,
    pub megabytes: u64,
}

/// The setting, the file with the token, and how it is sent.
type Token = (String, String, SecretForm);

#[derive(Clone, Debug)]
pub(super) enum What {
    /// TypeScript or WebAssembly, from this file.
    Code(String),
    /// A program that speaks the contract, with what its command gets from the environment.
    Program(Vec<String>, Vec<String>),
}

impl Talk {
    /// Stands for the connection as it is now, with when each file of a token was written. A wait
    /// that a server asked for was for the one as it was.
    pub(super) fn as_now(&self, content: &str) -> String {
        let written = self.secrets.iter().map(|(_, name, _)| {
            let named = self
                .settings
                .get(name)
                .map_or(name.as_str(), String::as_str);
            let file = match named.strip_prefix("~/") {
                Some(rest) => PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(rest),
                None => named.into(),
            };
            fs::metadata(file).and_then(|it| it.modified()).ok()
        });
        format!("{content} {:?}", written.collect::<Vec<_>>())
    }

    /// The settings, with who chose each, and where the tokens are.
    fn settings_of(&self, used: &[&Token]) -> Settings {
        let (by_author, mut by_person): (BTreeMap<_, _>, BTreeMap<_, _>) = self
            .settings
            .clone()
            .into_iter()
            .partition(|(name, _)| self.usual.contains(name));
        // The extension doesn't get these.
        let files = used.iter();
        by_person.extend(files.map(|(name, file, _)| (name.clone(), file.clone())));
        Settings {
            by_person,
            by_author,
        }
    }

    /// The tokens of a run. In one that only looks, where one is for looking, the other stays in its
    /// file. In one that changes something, the one for looking does.
    fn used_secrets(&self, looks: bool) -> Vec<&Token> {
        let is_used = |(_, _, how): &&Token| {
            how.looking == looks
                || !how.looking
                    && !self.secrets.iter().any(|(_, _, other)| {
                        other.looking && other.server == how.server && other.header == how.header
                    })
        };
        self.secrets.iter().filter(is_used).collect()
    }

    /// The tokens, read from their files.
    fn secrets_of(
        used: &[&Token],
        settings: &Settings,
    ) -> Result<Vec<Secret>, flab_extension::Trouble> {
        let secrets = used.iter().map(|(name, _, how)| {
            let how = How {
                server: how.server.clone(),
                header: how.header.clone(),
                form: how.form.clone(),
            };
            Secret::from_file(name, &how, settings)
        });
        secrets.collect()
    }

    /// The tokens that this run doesn't send, to take them out of what comes back too. One that
    /// can't be read can't be looked for.
    fn other_secrets(&self, used: &[&Token]) -> Vec<Secret> {
        let others = self.secrets.iter().filter(|one| !used.contains(one));
        others
            .filter_map(|one| {
                let settings = self.settings_of(&[one]);
                Self::secrets_of(&[one], &settings).ok()
            })
            .flatten()
            .map(Secret::only_hidden)
            .collect()
    }

    /// What the person should know about their tokens, although they work. One that can't be read
    /// says so when Flab asks the connection.
    pub(super) fn warnings(&self) -> Vec<String> {
        let all: Vec<_> = self.secrets.iter().collect();
        let secrets = Self::secrets_of(&all, &self.settings_of(&all)).unwrap_or_default();
        secrets.iter().filter_map(Secret::warning).collect()
    }
}

/// How asking it went.
pub(super) struct Talked {
    pub end: Result<(), Trouble>,
    /// How long a server wants to be left alone.
    pub wait: Option<Duration>,
    /// How far the clock of a server was ahead of this one.
    pub clock: Option<jiff::SignedDuration>,
    pub keep: Option<String>,
    /// What became of the request of a change.
    pub sent: Sent,
}

/// Why it isn't all there.
fn trouble(problem: impl Into<String>, todo: impl Into<String>) -> Trouble {
    Trouble {
        problem: clean(&problem.into(), false),
        todo: clean(&todo.into(), false),
    }
}

/// Where a program is, from the folders of `PATH` that don't depend on where one is.
pub(super) fn find(program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let path = env::var_os("PATH").unwrap_or_default();
    let mut places = env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(program));
    places.find(|place| {
        fs::metadata(place).is_ok_and(|it| it.is_file() && it.permissions().mode() & 0o111 != 0)
    })
}

impl Tools {
    /// Asks it, and hands over each line that it gives.
    pub(super) async fn talk(&self, talk: Talk, heard: impl FnMut(&[u8])) -> Talked {
        match self.job_of(&talk).await {
            Ok((job, _held)) => {
                let finished = self.shared.host.ask(&job, heard).await;
                let refused = |it: flab_extension::Trouble| trouble(it.problem, it.todo);
                Talked {
                    end: finished.end.map_err(refused),
                    wait: finished.wait,
                    clock: finished.clock,
                    keep: finished.keep,
                    sent: finished.sent,
                }
            }
            Err(trouble) => Talked {
                end: Err(trouble),
                wait: None,
                clock: None,
                keep: None,
                sent: Sent::No,
            },
        }
    }

    /// What to run, with the folder that it starts in, which is held until it has ended.
    async fn job_of(&self, talk: &Talk) -> Result<(Job, impl Sized + use<>), Trouble> {
        let mut programs = Programs::default();
        for (name, how) in &talk.runs {
            let found = find(name);
            let found =
                found.ok_or_else(|| trouble(format!("“{name}” isn’t installed."), how.as_str()))?;
            programs.found.insert(name.clone(), found);
        }
        let cant = |error: &dyn std::fmt::Display| {
            trouble(
                format!("Flab couldn’t start “{}”: {error}.", talk.title),
                "Look again.",
            )
        };
        let (folder, held) = self.new_folder(&talk.files).map_err(|error| cant(&error))?;
        let code = match &talk.run {
            // The bytes that the person was shown.
            What::Code(main) if is_compiled(main) => {
                let component = talk.files.get(main).cloned();
                Code::WebAssembly(component.ok_or_else(|| cant(&"its file is missing"))?)
            }
            What::Code(main) => {
                let out = tempfile::tempdir().map_err(|error| cant(&error))?;
                let builder = &self.shared.builder;
                let built = builder.build_connector(folder.path(), main, Some(out.path()));
                if let Err(problems) = built.await {
                    let first = problems.into_iter().next();
                    return Err(first.map_or_else(
                        || cant(&"it can't be built"),
                        |first| {
                            let file = first.file.display();
                            let line = first.line.map_or(String::new(), |line| format!(":{line}"));
                            trouble(format!("{file}{line}: {}", first.message), first.fix)
                        },
                    ));
                }
                Code::TypeScript {
                    code: fs::read_to_string(out.path().join("main.js"))
                        .map_err(|error| cant(&error))?,
                    map: fs::read(out.path().join("main.js.map")).ok(),
                }
            }
            What::Program(words, more) => Code::Program(Program {
                words: words.clone(),
                folder: folder.path().to_owned(),
                environment: environment(folder.path(), more),
                contract: Some(flab_extension::VERSION),
            }),
        };
        programs.folder = folder.path().to_owned();
        programs.environment = environment(folder.path(), &[]);
        let refused = |it: flab_extension::Trouble| trouble(it.problem, it.todo);
        let used = talk.used_secrets(talk.change.is_none());
        let settings = talk.settings_of(&used);
        let reach = Reach::new(&talk.talks_to, &settings).map_err(refused)?;
        let mut secrets = Talk::secrets_of(&used, &settings).map_err(refused)?;
        secrets.extend(talk.other_secrets(&used));
        let job = Job {
            code,
            give: talk.gives.to_owned(),
            settings,
            reach,
            secrets,
            // What an extension says of itself doesn't count here: a look for agents never
            // changes anything.
            changes: talk.changes && talk.gives == super::connections::TICKET,
            change: talk.change.clone(),
            about: talk.about.clone(),
            find: talk.find.clone(),
            programs,
            kept: talk.kept.clone(),
            limits: Limits {
                time: Duration::from_secs(talk.seconds),
                output: usize::try_from(talk.megabytes).unwrap_or(usize::MAX) * 1_000_000,
                ..Limits::default()
            },
        };
        Ok((job, (folder, held)))
    }
}
