//! The settings of a connection, and who chose them.

use std::collections::BTreeMap;

/// What a person wrote into a connection, and what the file of the extension suggests for the rest.
///
/// The extension gets both alike. But only a person can choose a server at home, or a file with a
/// token: see `docs/decisions/0075-where-typescript-runs.md#which-servers`. Both have to be named where this is made,
/// so that nobody takes one for the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub by_person: BTreeMap<String, String>,
    /// The defaults. One that a person also wrote doesn't count.
    pub by_author: BTreeMap<String, String>,
}

impl Settings {
    /// A value, and whether a person chose it.
    pub(crate) fn get(&self, name: &str) -> Option<(&str, bool)> {
        let chosen = self.chosen(name).map(|value| (value, true));
        chosen.or_else(|| Some((self.by_author.get(name)?.as_str(), false)))
    }

    /// Only what a person wrote.
    pub(crate) fn chosen(&self, name: &str) -> Option<&str> {
        self.by_person.get(name).map(String::as_str)
    }

    /// What the extension gets.
    pub(crate) fn without(&self, secrets: &[&str]) -> BTreeMap<&str, &str> {
        let all = self.by_author.iter().chain(&self.by_person);
        all.map(|(name, value)| (name.as_str(), value.as_str()))
            .filter(|(name, _)| !secrets.contains(name))
            .collect()
    }
}
