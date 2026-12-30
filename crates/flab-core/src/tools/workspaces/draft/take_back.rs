//! "Take it back" after "Keep": the tools and the workspace together, or nothing.

use std::fs;

use flab_runner::asker::Asker;
use serde::Deserialize;
use serde_json::Value;

use super::keep::{commit, marks};
use super::{About, Actor, Before, Did, Draft, Step, known, last_entry, write_drafted};
use crate::error::at;
use crate::interface::Interface;
use crate::repository::{Files, Repository};
use crate::tools::edit::{Planned, may_edit, plan};
use crate::tools::shown::{self, InTalk};
use crate::tools::workspaces::{Kept, read_kept};
use crate::tools::{Tools, lock};
use crate::{Error, Result};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeBack {
    /// The `turn` of the draft that the person saw.
    pub turn: u64,
    /// New for each press, and the same when it's sent again.
    pub key: String,
}

impl Tools {
    /// Only a person does this, on Flab's page. Answers with the draft, which isn't kept then.
    pub async fn take_back_draft(
        &self,
        id: &str,
        wanted: TakeBack,
        flab: Interface,
        by: &Asker,
    ) -> Result<Value> {
        may_edit(by)?;
        if wanted.key.is_empty() || wanted.key.len() > 100 {
            return Err(Error::Invalid("`key` is missing or too long".to_owned()));
        }
        let by = by.clone();
        self.blocking(id, move |tools, id| {
            tools.try_take_back(id, &wanted, &flab, &by)?;
            tools.draft_view(id)
        })
        .await
    }

    fn try_take_back(
        &self,
        id: &str,
        wanted: &TakeBack,
        flab: &Interface,
        by: &Asker,
    ) -> Result<()> {
        let _one = lock(&self.shared.editing);
        let core = self.core();
        let dir = core.conversation_folder(id)?;
        let mut draft = Draft::open(&dir)?;
        if draft.meta.taken_back.as_ref() == Some(&wanted.key) {
            return Ok(());
        }
        let (Some(kept), Some(about)) = (draft.meta.kept.clone(), &draft.meta.about) else {
            let message = "there is nothing to take back";
            return Err(Error::Conflict(message.to_owned()));
        };
        let set_by = about.set_by;
        if wanted.turn != draft.meta.turn {
            let message = "the draft changed meanwhile. Look at it again";
            return Err(Error::Conflict(message.to_owned()));
        }
        let Before {
            name,
            base_turn,
            base_hash,
            file,
            marks: written,
            committed,
        } = kept.before;
        let changed = |what: String| {
            Error::Conflict(format!(
                "{what} was changed since you kept it, so nothing was taken back"
            ))
        };

        // What the workspace goes back to, if "Keep" wrote it.
        let kept_file = self.kept_file(&kept.name);
        let current = fs::read(&kept_file).ok();
        let next = match &written {
            None => None,
            Some(written) => {
                let mut now: Kept = read_kept(core.data(), &kept.name).unwrap_or_default();
                if marks(&now) != *written {
                    return Err(changed(format!("the workspace {}", kept.name)));
                }
                match name {
                    // It didn't exist before.
                    None => Some(None),
                    Some(_) => {
                        let old = file
                            .as_deref()
                            .and_then(|one| serde_json::from_str::<Kept>(one).ok());
                        let old = old.unwrap_or_default();
                        now.yours = old.yours;
                        now.before = old.before;
                        now.made = old.made;
                        now.own = old.own;
                        now.settings = old.settings;
                        now.turn += 1;
                        Some(Some(now))
                    }
                }
            }
        };

        // And the tools.
        let repository = (!committed.is_empty())
            .then(|| -> Result<_> {
                let flab = core
                    .flab_folder()?
                    .ok_or_else(|| Error::Conflict("there is no Flab repository".to_owned()))?;
                let whole = Repository::open_at_top(&flab)?;
                whole.check()?;
                let held = whole.hold()?;
                Ok((Repository::open(&flab)?, whole, held))
            })
            .transpose()?;
        let mut planned: Vec<(String, Planned)> = Vec::new();
        // Those that weren't there before.
        let mut gone = Vec::new();
        if let (Some((tools, ..)), Some(commit)) = (&repository, &kept.commit) {
            for tool in &committed {
                let now = tools.now(tool)?;
                if now.files != tools.then(tool, commit)? {
                    return Err(changed(format!("the tool {tool}")));
                }
                let files: Files = tools.before(tool, commit)?;
                if files.is_empty() {
                    gone.push(tool.clone());
                }
                let message = format!("Take back the tool {tool}");
                let one = plan(tools, tool, now, files, message, Vec::new())?;
                planned.extend(one.map(|one| (tool.clone(), one)));
            }
        }

        if let Some(next) = &next {
            let _one = lock(&self.shared.opening);
            match next {
                Some(next) => self.keep_workspace(&kept.name, next)?,
                None => fs::remove_file(&kept_file).map_err(at(&kept_file))?,
            }
        }
        if let Some((_, whole, held)) = &repository
            && !planned.is_empty()
        {
            let names = committed.join(", ");
            let message = format!("Take back the tools {names} of the workspace {}", kept.name);
            if let Err(error) = commit(whole, held, &kept.name, &planned, Some(message)) {
                if next.is_some()
                    && let Some(current) = &current
                {
                    let _one = lock(&self.shared.opening);
                    fs::write(&kept_file, current).map_err(at(&kept_file))?;
                }
                return Err(error);
            }
        }
        drop(repository);
        for tool in &gone {
            self.forget_yes(tool)?;
        }

        let revisions = shown::read(&dir);
        for tool in &committed {
            if let Some(one) = revisions.iter().find(|one| one.name == *tool) {
                let of = InTalk {
                    id: id.to_owned(),
                    revision: one.revision,
                };
                shown::take_back(core, tool, &of, by)?;
            }
        }

        // The draft is there again: what was kept, or what was done with it since.
        let latest = draft.latest()?;
        let source = if latest.turn == kept.turn {
            let versions = &draft.meta.versions;
            let before = versions.len().checked_sub(2).map(|index| &versions[index]);
            before.map_or(latest.source, |one| one.source)
        } else {
            latest.source
        };
        let text = draft.content(source)?;
        draft.meta.about = Some(About { name, set_by });
        draft.meta.base_turn = base_turn;
        draft.meta.base_hash = base_hash;
        draft.meta.kept = None;
        draft.meta.taken_back = Some(wanted.key.clone());
        let stem = draft.stem(id);
        let step = Step {
            by: Actor::Person,
            did: Did::TakenBack,
            source: Some(source),
            message: 0,
            after: last_entry(core, id),
            known: &known::known(core, &dir, &flab.manifests()?),
        };
        draft.push(&text, &stem, step)?;
        write_drafted(core, id, &draft)?;
        self.tell_about_workspaces()?;
        self.want();
        Ok(())
    }
}
