//! What a product names to prepare each private copy, and the yes of a person to it. A person allows
//! the commands as they are, for one repository, on Flab's page, and again when they change. The yes
//! is kept as the one to a named command is, in `approvals/prepare/<product>.json` in the data
//! folder, so whoever writes into a repository or into a definition can't give it. See
//! `docs/decisions/0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy`.

use std::path::{Path, PathBuf};

use flab_factory::Product;
use flab_runner::Preparation;
use flab_runner::asker::{Asker, Who};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::model::Ref;
use crate::tools::{Approval, approvals_in, change_approvals_in, hex};
use crate::{Core, Error, Result, may_change};

/// What would prepare a private copy of one repository.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preparing {
    /// The repository of the product that this is about, as the product writes it.
    pub repository: String,
    /// In the order in which they run.
    pub commands: Vec<String>,
    /// How long each may take.
    pub timeout_seconds: u64,
    /// Stands for all of this, in this repository. Allowing names it, so nobody allows what they
    /// didn't see.
    pub content: String,
    pub allowed: bool,
    /// What a person allowed here before, if it was something else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Preparation>,
}

impl Preparing {
    pub(crate) fn preparation(&self) -> Preparation {
        Preparation {
            commands: self.commands.clone(),
            timeout_seconds: self.timeout_seconds,
            ask: None,
        }
    }
}

impl Core {
    /// Nothing if the product names no commands. `folder` is the repository on this computer.
    pub(crate) fn preparing(
        &self,
        product: &Product,
        repository: &str,
        folder: &Path,
    ) -> Option<Preparing> {
        let named = product.prepare.as_ref()?;
        let now = Preparation {
            commands: named.commands.clone(),
            timeout_seconds: named.timeout_seconds,
            ask: None,
        };
        let text = text_of(&now);
        let place = place_of(folder);
        let before = approvals_in(self.data(), &file_of(&product.name)).remove(&place);
        let allowed = before.as_ref().is_some_and(|yes| yes.content == text);
        let before = before.filter(|_| !allowed);
        Some(Preparing {
            repository: repository.to_owned(),
            content: hex(&Sha256::digest(json!([place, text]).to_string())),
            before: before.and_then(|yes| serde_json::from_str(&yes.content).ok()),
            allowed,
            commands: now.commands,
            timeout_seconds: now.timeout_seconds,
        })
    }

    /// What runs in a new copy. Refused while a person hasn't allowed it as it is.
    pub(crate) fn preparation(
        &self,
        product: &Product,
        folder: &Path,
    ) -> Result<Option<Preparation>> {
        // Which of its repositories it is only matters to whoever is asked.
        match self.preparing(product, "", folder) {
            None => Ok(None),
            Some(preparing) if preparing.allowed => Ok(Some(preparing.preparation())),
            Some(_) => Err(Error::NotAllowed(format!(
                "the commands that prepare a private copy of `{}` aren't allowed as they are now. \
                 Only a person can allow a command, on Flab's page, where a conversation about it \
                 starts",
                product.name
            ))),
        }
    }

    /// `content` is the one of [`Preparing`] that the person saw.
    pub fn allow_preparing(
        &self,
        product: &str,
        repository: Option<&str>,
        content: &str,
        by: &Asker,
    ) -> Result<Preparing> {
        if by.who != Who::Person {
            let message = "only a person can allow a command, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let (product, name, folder) = self.product_folder(product, repository)?;
        let missing = || {
            let message = format!("`{}` names no commands that prepare a copy", product.name);
            Error::NotFound(message)
        };
        let now = self
            .preparing(&product, &name, &folder)
            .ok_or_else(missing)?;
        if now.content != content {
            return Err(Error::Conflict(
                "the commands that prepare a copy have changed since you saw them, so they aren't \
                 allowed"
                    .to_owned(),
            ));
        }
        let text = text_of(&now.preparation());
        let approval = Approval::of_text(folder.clone(), text, by.clone());
        self.change_preparing(&product.name, |all| {
            all.insert(place_of(&folder), approval);
        })?;
        Ok(Preparing {
            allowed: true,
            before: None,
            ..now
        })
    }

    /// Takes the yes back.
    pub fn withdraw_preparing(
        &self,
        product: &str,
        repository: Option<&str>,
        by: &Asker,
    ) -> Result<()> {
        may_change(by)?;
        let (product, _, folder) = self.product_folder(product, repository)?;
        self.change_preparing(&product.name, |all| {
            all.remove(&place_of(&folder));
        })
    }

    fn change_preparing(
        &self,
        product: &str,
        change: impl FnOnce(&mut std::collections::BTreeMap<String, Approval>),
    ) -> Result<()> {
        let event = ("product.changed", &Ref::product(product));
        change_approvals_in(self, &file_of(product), event, change)?;
        Ok(())
    }

    /// A product, and one of its repositories with where it is on this computer.
    pub(crate) fn product_folder(
        &self,
        product: &str,
        repository: Option<&str>,
    ) -> Result<(Product, String, PathBuf)> {
        let settings = self.settings()?;
        let product = settings.product(product)?;
        let (name, folder) = settings.one_repository_of(&product, repository)?;
        let (name, folder) = (name.to_owned(), folder.to_owned());
        Ok((product, name, folder))
    }
}

/// Only for a name that [`Core::product_folder`] found, so it names a file in one folder.
fn file_of(product: &str) -> String {
    format!("prepare/{product}")
}

/// A repository, however the settings write the way to it.
fn place_of(folder: &Path) -> String {
    let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    folder.to_string_lossy().into_owned()
}

fn text_of(preparation: &Preparation) -> String {
    serde_json::to_string(preparation).expect("it is valid JSON")
}
