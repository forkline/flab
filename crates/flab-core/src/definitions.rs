//! The Flab repository, and what only this machine knows about it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flab_factory::{Factory, FactoryVersion, Problem, Product};
use flab_runner::git;
use flab_runner::harness::{first_engine, in_every_settings};
use serde::{Deserialize, Serialize};

use crate::day::DailyFile;
use crate::error::at;
use crate::{Error, Result};

/// `settings.json` in the data folder. Paths are full ones.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// The Git folder with `products/`, `factories/` and `tools/`.
    flab_repository: Option<PathBuf>,
    /// Where the repositories that products name are on this machine.
    repositories: BTreeMap<String, PathBuf>,
    /// The commands that start engines, by name.
    pub engines: BTreeMap<String, Vec<String>>,
    /// Who makes a tool when somebody asks for one.
    pub tool_maker: ToolMaker,
    /// The engine and model of a conversation, unless somebody chooses others.
    pub conversation: ToolMaker,
    /// The usual model of each engine, by the engine's name.
    pub models: BTreeMap<String, String>,
    /// After how many minutes without use the engine of a conversation ends. `null` keeps it.
    #[serde(default = "ten")]
    pub idle_minutes: Option<f64>,
    /// The person's own file of a day, such as `~/notes/{year}/{month}/{day}.md`. Flab only reads it.
    pub daily_file: Option<DailyFile>,
    /// The person's editor, by its name in the list of [`crate::editor`]. Any other name opens nothing.
    pub editor: Option<String>,
    /// `false` keeps Flab from switching on the list of tasks of an engine. See
    /// [`Self::lists_tasks`].
    pub task_lists: Option<bool>,
    /// Whether a notification of the desktop says that a conversation waits. Without it, it does.
    pub notifications: Option<bool>,
    /// The keys of Flab's actions that a person changed. Only the page reads them, and it ignores
    /// what it can't use, so anything fits here.
    pub keys: serde_json::Value,
    /// The file these came from.
    #[serde(skip)]
    file: PathBuf,
}

/// Without any of this, it is the usual engine, with its usual model.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct ToolMaker {
    /// One of `engines`.
    pub engine: Option<String>,
    /// As the engine calls it. Written for `engine`, or without it for [`first_engine`], and counts
    /// only while that engine has no usual model in `models`.
    pub model: Option<String>,
}

impl ToolMaker {
    /// The model that this names, if it was written for `engine`.
    pub fn model_of(&self, engine: &str) -> Option<&str> {
        let written_for = self.engine.as_deref().unwrap_or_else(|| first_engine());
        let model = self.model.as_deref().filter(|_| written_for == engine);
        model.filter(|model| !model.trim().is_empty())
    }
}

/// The model as a person wrote it for a conversation, a request or the settings, or why it can't be
/// one. Whether the engine has it, only the engine can say.
pub(crate) fn checked_model(model: &str) -> Result<String> {
    let model = model.trim();
    if flab_runner::is_model(model) {
        return Ok(model.to_owned());
    }
    Err(Error::Invalid(
        "write the model as the engine calls it, or choose the usual one".to_owned(),
    ))
}

#[expect(clippy::unnecessary_wraps)]
fn ten() -> Option<f64> {
    Some(10.0)
}

impl Settings {
    pub fn load(file: &Path) -> Result<Self> {
        let mut settings = match fs::read(file) {
            Ok(json) => serde_json::from_slice(&json)
                .map_err(|error| Error::Invalid(format!("{}: {error}", file.display())))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self {
                idle_minutes: ten(),
                ..Self::default()
            },
            Err(error) => return Err(at(file)(error)),
        };
        if settings.idle_minutes.is_some_and(|minutes| minutes < 0.0) {
            let message = "`idle_minutes` is a number from 0, or `null` for never";
            return Err(Error::Invalid(format!("{}: {message}", file.display())));
        }
        settings.file = file.to_owned();
        for (name, command) in in_every_settings() {
            settings.engines.entry(name).or_insert(command);
        }
        Ok(settings)
    }

    /// Whether the engine of a conversation gets a list of tasks, which it does unless somebody
    /// switched that off.
    pub fn lists_tasks(&self) -> bool {
        self.task_lists != Some(false)
    }

    /// The model of `engine` while nobody chooses one for a conversation or a request: the usual
    /// one of that engine, or else the one that `usage`, which is `conversation` or `tool_maker`,
    /// names for it. Without one, the engine picks. A model of one engine is never another's.
    pub fn model_for(&self, engine: &str, usage: &ToolMaker) -> Option<String> {
        let usual = self.models.get(engine).map(String::as_str);
        let usual = usual.filter(|model| !model.trim().is_empty());
        usual.or_else(|| usage.model_of(engine)).map(str::to_owned)
    }

    fn flab_repository(&self) -> Result<&Path> {
        let hint = r#""flab_repository": "/path/to/your/flab""#;
        self.full_path(self.flab_repository.as_ref(), "your Flab repository", hint)
    }

    /// The Flab repository, if this machine has one.
    pub fn flab_folder(&self) -> Option<PathBuf> {
        self.flab_repository().ok().map(Path::to_owned)
    }

    /// The folders of all the repositories that are named here, and of the Flab repository.
    pub(crate) fn folders(&self) -> impl Iterator<Item = &Path> {
        let all = self.repositories.values().chain(&self.flab_repository);
        all.map(PathBuf::as_path).filter(|path| path.is_absolute())
    }

    /// The names of the products, in order.
    pub fn products(&self) -> Result<Vec<String>> {
        let folder = self.flab_repository()?.join("products");
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(at(&folder)(error)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(at(&folder))?;
            let name = entry.file_name().into_string().ok();
            names.extend(name.filter(|name| check_name(name).is_ok() && entry.path().is_dir()));
        }
        names.sort();
        Ok(names)
    }

    /// Products are read as they are now, not from a commit.
    pub fn product(&self, name: &str) -> Result<Product> {
        check_name(name)?;
        let products = self.flab_repository()?.join("products");
        let folder = products.join(name);
        if !folder.is_dir() {
            let message = format!("there is no product `{name}` in {}", products.display());
            return Err(Error::NotFound(message));
        }
        Product::load(&folder).map_err(|problems| invalid(&problems))
    }

    /// The local copy of the product's repository.
    pub fn repository_of(&self, product: &Product) -> Result<&Path> {
        let [repository] = product.repositories.as_slice() else {
            return Err(Error::Invalid(format!(
                "`{}` has several repositories, and Flab can only work on products with one yet",
                product.name
            )));
        };
        self.repository(repository)
    }

    /// One of the product's repositories with its local copy, by default the first.
    pub fn one_repository_of<'a>(
        &'a self,
        product: &'a Product,
        name: Option<&str>,
    ) -> Result<(&'a str, &'a Path)> {
        let mut all = product.repositories.iter();
        let found = match name {
            Some(name) => all.find(|repository| *repository == name),
            None => all.next(),
        };
        let repository = found.ok_or_else(|| {
            let known = product.repositories.join(", ");
            let product = &product.name;
            Error::Invalid(match name {
                Some(name) => format!("`{product}` has no repository `{name}`. It has: {known}"),
                None => format!("`{product}` has no repository"),
            })
        })?;
        Ok((repository, self.repository(repository)?))
    }

    /// Where the repository that a product names so is on this computer, if the settings say it.
    pub(crate) fn folder_of(&self, name: &str) -> Option<&Path> {
        self.repositories.get(name).map(PathBuf::as_path)
    }

    fn repository(&self, name: &str) -> Result<&Path> {
        let hint = format!(r#""repositories": {{ "{name}": "/path/to/it" }}"#);
        self.full_path(self.repositories.get(name), name, &hint)
    }

    fn full_path<'a>(&self, path: Option<&'a PathBuf>, what: &str, hint: &str) -> Result<&'a Path> {
        let path = path.filter(|path| path.is_absolute());
        path.map(PathBuf::as_path).ok_or_else(|| {
            let file = self.file.display();
            Error::Invalid(format!(
                "Flab doesn't know where {what} is on this machine. Write its full path in {file}, \
                 such as {{ {hint} }}"
            ))
        })
    }

    /// The factory at a commit of the Flab repository, and the full hash of that commit.
    ///
    /// `wanted` is `name` or `name@commit`, by default the product's own. Without a commit it is the
    /// latest one. Changes that aren't committed don't count.
    pub async fn factory(
        &self,
        wanted: Option<&str>,
        product: &Product,
    ) -> Result<(Factory, String)> {
        let (name, commit) = match (wanted, &product.factory) {
            (Some(wanted), _) => match wanted.parse::<FactoryVersion>() {
                Ok(version) => (version.factory, version.commit),
                Err(()) => (wanted.to_owned(), "HEAD".to_owned()),
            },
            (None, Some(version)) => (version.factory.clone(), version.commit.clone()),
            (None, None) => {
                let product = &product.name;
                let message = format!("`{product}` has no default factory, so choose one");
                return Err(Error::Invalid(message));
            }
        };
        check_name(&name)?;
        let flab = self.flab_repository()?;
        let commit = git::resolve(flab, &commit).await?;
        let version = format!("{name}@{}", &commit[..7]);
        let folder = format!("{commit}:./factories/{name}");
        let files = git::list(flab, &folder)
            .await
            .map_err(|_| Error::NotFound(format!("there is no factory {version}")))?;

        let copy = tempfile::tempdir().map_err(at(&std::env::temp_dir()))?;
        let write = async |file: &str| {
            let text = git::read(flab, &format!("{folder}/{file}")).await?;
            let path = copy.path().join(file);
            fs::write(&path, text).map_err(at(&path))
        };
        if files.iter().any(|file| file == "factory.yaml") {
            write("factory.yaml").await?;
        }
        if files.iter().any(|file| file == "workers") {
            let workers = copy.path().join("workers");
            fs::create_dir(&workers).map_err(at(&workers))?;
            for worker in git::list(flab, &format!("{folder}/workers")).await? {
                if worker.ends_with(".md") {
                    write(&format!("workers/{worker}")).await?;
                }
            }
        }
        let factory = Factory::load(copy.path()).map_err(|mut problems| {
            for problem in &mut problems {
                let file = problem.file.strip_prefix(copy.path());
                problem.file = Path::new(&version).join(file.unwrap_or(&problem.file));
            }
            invalid(&problems)
        })?;
        Ok((factory, commit))
    }
}

/// Whether it can be the name of a product or a factory.
pub(crate) fn is_name(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !name.is_empty() && name.chars().all(allowed)
}

/// So that it can be used as the name of a folder.
fn check_name(name: &str) -> Result<()> {
    if is_name(name) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "`{name}` isn't a name. Names have letters, digits, `-` and `_`, and a factory can be \
         followed by `@` and a commit of at least 7 characters"
    )))
}

fn invalid(problems: &[Problem]) -> Error {
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    Error::Invalid(problems.join("\n\n"))
}
