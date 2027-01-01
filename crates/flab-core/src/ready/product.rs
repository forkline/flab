//! Changing the checks and the default factory of a product that is there, as a plan like the
//! others. Everything else in its file stays as it is.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;

use flab_factory::{Factory, FactoryVersion, Product, Work};
use flab_runner::git::{Place, View};
use serde_json::{Map, Value};

use super::{
    Act, Change1, How, Kind, NewCheck, Planned, changeable, need_identity, no_room, read_or_none,
    said,
};
use crate::definitions::{Settings, is_name};
use crate::error::at;
use crate::repository::{Edits, File, Repository};
use crate::{Core, Error, Result};

const FILE: &str = "product.yaml";

/// The file as Flab will read it, or why it can't.
pub(super) fn load(text: &str) -> Result<Product> {
    let folder = tempfile::tempdir().map_err(at(&env::temp_dir()))?;
    let path = folder.path().join(FILE);
    fs::write(&path, text).map_err(|e| no_room(e, &path))?;
    Product::load(folder.path()).map_err(|problems| {
        let said: Vec<_> = problems.iter().map(ToString::to_string).collect();
        Error::Invalid(said.join("\n\n"))
    })
}

/// The checks as they should be, by name. Only what is new or different has to be one line.
fn wanted_checks(checks: &[NewCheck], now: &Product) -> Result<Map<String, Value>> {
    let mut wanted = Map::new();
    for check in checks {
        let name = &check.name;
        if !is_name(name) {
            return Err(Error::Invalid(format!(
                "`{name}` can't be the name of a check. Names have letters, digits, `-` and `_`"
            )));
        }
        let is_same = now.check(name) == Some(&check.command);
        let is_line =
            !check.command.trim().is_empty() && !check.command.chars().any(char::is_control);
        if !is_same && !is_line {
            return Err(Error::Invalid(format!(
                "write the command of `{name}` on one line"
            )));
        }
        let command = Value::from(check.command.as_str());
        if wanted.insert(name.clone(), command).is_some() {
            return Err(Error::Invalid(format!("there are two checks `{name}`")));
        }
    }
    Ok(wanted)
}

/// `name@commit` for what was chosen: a factory's name, which is taken as it is committed now, or a
/// name with a commit, which has to have it.
fn version(flab: &Path, chosen: &str) -> Result<String> {
    let (name, commit) = match chosen.parse::<FactoryVersion>() {
        Ok(version) => (version.factory, Some(version.commit)),
        Err(()) => (chosen.to_owned(), None),
    };
    if !is_name(&name) {
        return Err(Error::Invalid(format!("`{chosen}` isn't a factory")));
    }
    let at_commit = commit.as_deref().unwrap_or("HEAD");
    let view =
        View::open(Place::of(flab)?.ok_or_else(|| {
            Error::Invalid(format!("{} isn't a Git repository", flab.display()))
        })?)?;
    let git = |arguments: &[&str]| {
        let mut command = view.git_in(flab);
        command.args(arguments);
        said(command)
    };
    let file = format!("{at_commit}:./factories/{name}/factory.yaml");
    if git(&["cat-file", "-e", &file]).is_err() {
        return Err(Error::Invalid(match commit {
            Some(commit) => format!("there is no factory `{name}` at the commit {commit}"),
            None => format!("there is no committed factory `{name}`. Save it first"),
        }));
    }
    let commit = match commit {
        Some(commit) => commit,
        None => git(&["rev-parse", "--short", "HEAD"]).map_err(Error::Failed)?,
    };
    Ok(format!("{name}@{commit}"))
}

/// The checks that the factory asks for and that the product won't have, for a warning.
fn lacking(flab: &Path, factory: &str, product: &Product) -> Vec<String> {
    let Ok(factory) = Factory::load(&flab.join("factories").join(factory)) else {
        return Vec::new();
    };
    let asked = factory.stages.iter().flat_map(|stage| match &stage.work {
        Work::Worker { checks, .. } | Work::Checks { checks } => checks.as_slice(),
        _ => &[],
    });
    let lacking: BTreeSet<_> = asked
        .filter(|check| product.check(check).is_none())
        .cloned()
        .collect();
    lacking.into_iter().collect()
}

impl Core {
    pub(super) fn plan_change_product(
        &self,
        planned: &mut Planned,
        settings: &Settings,
        product: &str,
        checks: Option<&[NewCheck]>,
        factory: Option<Option<&str>>,
    ) -> Result<()> {
        let flab = settings.flab_folder().ok_or_else(|| {
            Error::Conflict("Flab has no Flab repository yet. Make or choose one first".to_owned())
        })?;
        // Also fails if its file has mistakes, which a person has to repair first.
        let now = settings.product(product)?;
        let path = flab.join("products").join(product).join(FILE);
        if path.is_symlink() {
            return Err(Error::Invalid(format!(
                "{} is a link, so Flab leaves it as it is. Change it by hand",
                path.display()
            )));
        }
        // Read-only is refused here too.
        changeable(&path)?;
        let before = read_or_none(&path)?
            .ok_or_else(|| Error::NotFound(format!("there is no {}", path.display())))?;
        let cant = || {
            Error::Conflict(format!(
                "Flab can't change {} without rewriting it. Change it by hand",
                path.display()
            ))
        };
        let Ok(Value::Object(mut draft)) = flab_factory::read_draft(&before) else {
            return Err(cant());
        };
        let old = draft.clone();
        if let Some(checks) = checks {
            let checks = wanted_checks(checks, &now)?;
            if checks.is_empty() {
                draft.shift_remove("checks");
            } else if draft.contains_key("checks") {
                draft.insert("checks".to_owned(), Value::Object(checks));
            } else {
                // Below the repositories, where one would write them.
                let after = draft.keys().position(|key| key == "repositories");
                let at = after.map_or(draft.len(), |at| at + 1);
                draft.shift_insert(at, "checks".to_owned(), Value::Object(checks));
            }
        }
        match factory {
            None => {}
            Some(None) => {
                draft.shift_remove("factory");
            }
            Some(Some(chosen)) => {
                let kept = now
                    .factory
                    .as_ref()
                    .map(|one| format!("{}@{}", one.factory, one.commit));
                // What is pinned stays, also if the factory is gone meanwhile.
                if kept.as_deref() != Some(chosen) {
                    draft.insert("factory".to_owned(), Value::from(version(&flab, chosen)?));
                }
            }
        }
        if draft == old {
            planned.act = Act::Nothing;
            return Ok(());
        }
        let written = flab_factory::change_yaml(&before, &Value::Object(draft)).ok_or_else(cant)?;
        let new = load(&written.text)?;
        if (
            &new.name,
            &new.repositories,
            &new.automations,
            &new.elsewhere,
        ) != (
            &now.name,
            &now.repositories,
            &now.automations,
            &now.elsewhere,
        ) {
            return Err(cant());
        }

        need_identity()?;
        let repository = Repository::open_products(&flab)?;
        repository.check()?;
        let held = repository.now(product)?;
        let edits = Edits::from([(
            FILE.to_owned(),
            Some(File {
                bytes: written.text.clone().into_bytes(),
                runs: false,
            }),
        )]);
        repository.check_edits(product, &held, &edits)?;
        let message = format!("Change the product {product}");
        planned.says.push(format!(
            "Flab makes one commit in your Flab repository {}: “{message}”. Nothing runs.",
            flab.display()
        ));
        if held.uncommitted.contains(FILE) {
            planned.says.push(
                "What you changed by hand in this file and didn’t commit is committed first."
                    .to_owned(),
            );
        }
        if !written.lost.is_empty() {
            planned.says.push(format!(
                "These comments go with what is removed: {}",
                written.lost.join(" ")
            ));
        }
        if let Some(factory) = &new.factory {
            let lacking = lacking(&flab, &factory.factory, &new);
            if !lacking.is_empty() {
                planned.says.push(format!(
                    "The factory `{}` asks for the check `{}`, which this product won’t have, so \
                     its runs on it will be refused.",
                    factory.factory,
                    lacking.join("`, `")
                ));
            }
        }
        planned.files.push(Change1 {
            path,
            before: Some(before),
            after: written.text,
            how: How::WithGit,
        });
        planned.act = Act::Commit {
            kind: Kind::Products,
            folder: product.to_owned(),
            edits,
            message,
        };
        Ok(())
    }
}
