//! The servers that a tool may open pages of when somebody presses something in it, without a question
//! each time. See `docs/decisions/0014-isolated-tools.md#a-link-opens-with-the-press`.
//!
//! They are in the data folder, in `approvals/links/<tool>.json`. The page asks, and holds a tool to it:
//! an address that a tool put together can carry out what it read.

use std::fs;
use std::path::Path;

use flab_factory::check_tool_name;
use flab_runner::asker::{Asker, Who};

use super::added::extension_of;
use super::commands::Approval;
use super::{Found, Tools, is_added, reference};
use crate::{Error, Result, may_change};

const LINKS: &str = "links";
/// Longer than any name of a server.
const LONGEST: usize = 300;

impl Tools {
    /// `server` is as a browser writes the origin of an address, such as `https://example.com`.
    pub async fn allow_links(&self, tool: &str, server: &str, by: &Asker) -> Result<()> {
        if by.who != Who::Person {
            let message = "only a person can allow the links of a tool, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        if !is_server(server) {
            return Err(Error::Invalid(format!("{server:?} isn't a server")));
        }
        let (server, by) = (server.to_owned(), by.clone());
        self.blocking(tool, move |tools, tool| {
            let (found, _) = tools.find()?;
            let found = found.into_iter().find(|found| found.name == tool);
            let folder = found.map(|found| found.folder).ok_or_else(|| gone(tool))?;
            let event = ("tool.changed", &reference(tool));
            tools.change_approvals(&place(tool), event, |servers| {
                // A tool in another folder is another tool, except for one that was added: its folder is
                // another one with each version.
                servers.retain(|_, yes| is_added(tool) || yes.folder == folder);
                let new = || Approval::of_all(folder, by);
                servers.entry(server).or_insert_with(new);
            })
        })
        .await
    }

    /// Asks again before a page of any server.
    pub async fn withdraw_links(&self, tool: &str, by: &Asker) -> Result<()> {
        may_change(by)?;
        if !is_added(tool) && check_tool_name(tool, Path::new("")).is_some() {
            return Err(gone(tool));
        }
        self.blocking(tool, |tools, tool| tools.forget_links(tool))
            .await
    }

    pub(super) fn forget_links(&self, tool: &str) -> Result<()> {
        let event = ("tool.changed", &reference(tool));
        self.change_approvals(&place(tool), event, |servers| servers.clear())
    }

    /// The same for all tools of an extension, so that another one of its name asks for itself.
    pub(super) fn forget_links_of(&self, extension: &str) -> Result<()> {
        let Some((author, _)) = extension.split_once('/') else {
            return Ok(());
        };
        let folder = self.shared.core.data().join("approvals").join(LINKS);
        for entry in fs::read_dir(folder.join(author))
            .into_iter()
            .flatten()
            .flatten()
        {
            let file = entry.file_name().to_string_lossy().into_owned();
            let tool = format!("{author}/{}", file.trim_end_matches(".json"));
            if extension_of(&tool) == Some(extension) {
                self.forget_links(&tool)?;
            }
        }
        Ok(())
    }

    pub(super) fn opens(&self, found: &Found) -> Vec<String> {
        let servers = self.approvals(&place(&found.name)).into_iter();
        let still = servers.filter(|(_, yes)| is_added(&found.name) || yes.folder == found.folder);
        still.map(|(server, _)| server).collect()
    }
}

fn place(tool: &str) -> String {
    format!("{LINKS}/{tool}")
}

fn gone(tool: &str) -> Error {
    Error::NotFound(format!("there is no tool {tool:?}"))
}

fn is_server(text: &str) -> bool {
    let host = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    let is_part = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-_:[]".contains(c);
    text.len() <= LONGEST && host.is_some_and(|host| !host.is_empty() && host.chars().all(is_part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_an_origin_as_a_browser_writes_it() {
        for good in [
            "https://github.com",
            "http://localhost:3000",
            "http://[::1]:80",
        ] {
            assert!(is_server(good), "{good}");
        }
        for bad in [
            "",
            "github.com",
            "https://",
            "ftp://a.example",
            "https://a.example/path",
            "https://me@a.example",
            "https://A.example",
            "https://a.example\n",
        ] {
            assert!(!is_server(bad), "{bad}");
        }
    }
}
