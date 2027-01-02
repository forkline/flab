//! The files that a message can name. See
//! `docs/decisions/0057-the-field-is-flabs.md#commands-and-files`.

use flab_runner::asker::{Asker, Who};
use flab_runner::git::files::{self, Found};
use serde::Deserialize;

use crate::conversations::flab_folder_of;
use crate::{Core, Error, Result};

/// The longest text that files are looked for by.
const LONGEST: usize = 300;

/// The letters, and the folder: that of a conversation, of a product for a new one, or the person's
/// Flab repository.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileFilter {
    #[serde(default)]
    pub text: String,
    pub conversation: Option<String>,
    pub product: Option<String>,
    pub repository: Option<String>,
}

impl Core {
    /// The files that fit, by name only. Not for a tool, which may not know what is in a folder.
    pub async fn find_files(&self, filter: &FileFilter, by: &Asker) -> Result<Found> {
        if matches!(by.who, Who::Tool { .. }) {
            let message = "a tool can't look for files";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        if filter.text.chars().count() > LONGEST {
            let message = format!("write at most {LONGEST} characters to look for a file");
            return Err(Error::Invalid(message));
        }
        let folder = match (&filter.conversation, &filter.product) {
            (Some(id), None) => self.folder_to_open(id)?,
            (None, Some(product)) => {
                let settings = self.settings()?;
                let product = settings.product(product)?;
                let wanted = filter.repository.as_deref();
                settings.one_repository_of(&product, wanted)?.1.to_owned()
            }
            (None, None) => flab_folder_of(&self.settings()?)?,
            (Some(_), Some(_)) => {
                let message = "name a conversation or a product, and not both";
                return Err(Error::Invalid(message.to_owned()));
            }
        };
        if !folder.is_dir() {
            let message = format!("there is no folder {}", folder.display());
            return Err(Error::NotFound(message));
        }
        Ok(files::find(&folder, &filter.text).await?)
    }
}
