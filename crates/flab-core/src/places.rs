//! Which repository things are in, for the fact `repository` that tickets, work items,
//! conversations, runs and agents have. See `docs/decisions/0103-a-repository-is-an-address.md`.
//!
//! It is worked out when somebody looks and written nowhere, so it is there for what was made before
//! too. Addresses are read by [`flab_factory::repository_address`] only, and nothing is joined by a
//! name: an address comes from a product's own list, from the address of an issue or a pull request,
//! or from what a connector says.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use flab_factory::repository_address;
use flab_runner::talk::Place;

use crate::conversations::ConversationSummary;
use crate::model::{Of, Work};
use crate::{Core, Result};

/// The repositories of the products, as addresses.
#[derive(Debug, Default)]
pub struct Places {
    /// Of each product, the addresses of its repositories, each with where it is on this computer.
    products: HashMap<String, Vec<(String, Option<PathBuf>)>>,
    /// How many repositories a product names, also those that have no address.
    named: HashMap<String, usize>,
}

impl Places {
    /// The addresses of all repositories of a product.
    pub fn of_product(&self, product: Option<&str>) -> Vec<String> {
        let all = product.and_then(|name| self.products.get(name));
        each_once(
            all.into_iter()
                .flatten()
                .map(|(address, _)| address.clone()),
        )
    }

    /// The names of the products that name this repository.
    pub fn products_of(&self, address: &str) -> Vec<String> {
        let has = |(_, all): &(&String, &Vec<(String, Option<PathBuf>)>)| {
            all.iter().any(|(one, _)| one.eq_ignore_ascii_case(address))
        };
        let mut names: Vec<String> = self
            .products
            .iter()
            .filter(has)
            .map(|(name, _)| name.clone())
            .collect();
        names.sort();
        names
    }

    /// Every address that a product names.
    pub fn all(&self) -> impl Iterator<Item = &str> {
        let mut names: Vec<&String> = self.products.keys().collect();
        names.sort();
        let all = names.into_iter().flat_map(|name| &self.products[name]);
        all.map(|(address, _)| address.as_str())
    }

    /// A conversation works in one repository of its product. With several, its place says which.
    fn of_conversation(&self, product: Option<&str>, place: Option<&Place>) -> Vec<String> {
        let Some(name) = product else {
            return Vec::new();
        };
        if self.named.get(name) == Some(&1) {
            return self.of_product(product);
        }
        let folder = match place {
            Some(Place::Copy { repository, .. }) => repository,
            Some(Place::Folder { path, .. }) => path,
            Some(Place::Empty) | None => return Vec::new(),
        };
        let same = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let folder = same(folder);
        let all = self.products.get(name).into_iter().flatten();
        each_once(
            all.filter(|(_, path)| path.as_deref().is_some_and(|path| same(path) == folder))
                .map(|(address, _)| address.clone()),
        )
    }

    /// Those of its product, and that of the issue or pull request that it was made from.
    /// A check of a branch or pull request from elsewhere is in the repository that the pull
    /// request is in, not in a fork that has the branch. Anything else is where its product is.
    pub fn of_run(&self, product: Option<&str>, of: Option<&Of>) -> Vec<String> {
        match of {
            Some(of) => repository_address(&of.repository).into_iter().collect(),
            None => self.of_product(product),
        }
    }

    pub fn of_work(&self, work: &Work) -> Vec<String> {
        let from = crate::query::ticket_of(work).and_then(|url| of_page(url, None));
        each_once(
            from.into_iter()
                .chain(self.of_product(work.product.as_deref())),
        )
    }
}

/// Without those that are there twice, however they are written.
pub fn each_once(all: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let all = all.into_iter();
    all.filter(|one| seen.insert(one.to_ascii_lowercase()))
        .collect()
}

/// The repository of an issue or a pull request, by the address of its page, such as
/// `https://github.com/acme/shop/pull/7`. `container` is the repository that the tracker names, and
/// then the address has to end with it, so that a tracker with projects of its own makes none up.
pub fn of_page(url: &str, container: Option<&str>) -> Option<String> {
    let url = url.split(['?', '#']).next()?.trim_end_matches('/');
    let (rest, number) = url.rsplit_once('/')?;
    let (rest, what) = rest.rsplit_once('/')?;
    if number.is_empty()
        || !number.bytes().all(|byte| byte.is_ascii_digit())
        || !["issues", "pull", "pulls", "merge_requests"].contains(&what)
        || !url.starts_with("https://") && !url.starts_with("http://")
    {
        return None;
    }
    let address = repository_address(rest.strip_suffix("/-").unwrap_or(rest))?;
    let (_, path) = address.split_once('/')?;
    match container {
        // A name alone is a project of a tracker, and says nothing about a repository.
        Some(container) if !container.contains('/') => None,
        Some(container) => {
            let end = address.len().checked_sub(container.len() + 1)?;
            let end = address.get(end..)?;
            (end.starts_with('/') && end[1..].eq_ignore_ascii_case(container)).then_some(address)
        }
        // An owner and a name at least, because a number alone is in many trackers.
        None => path.contains('/').then_some(address),
    }
}

impl Core {
    /// The repositories of the products as they are now. A product with a mistake has none, and
    /// without settings there are none: runs and work are still shown then.
    pub(crate) fn places(&self) -> Result<Places> {
        let mut places = Places::default();
        let Ok(settings) = self.settings() else {
            return Ok(places);
        };
        if settings.flab_folder().is_none() {
            return Ok(places);
        }
        for name in settings.products().unwrap_or_default() {
            let Ok(product) = settings.product(&name) else {
                continue;
            };
            let addresses = product.repositories.iter().filter_map(|written| {
                let address = repository_address(written)?;
                Some((address, settings.folder_of(written).map(Path::to_owned)))
            });
            places
                .named
                .insert(name.clone(), product.repositories.len());
            places.products.insert(name, addresses.collect());
        }
        Ok(places)
    }

    /// Writes into each conversation which repository it works in.
    pub(crate) fn place_conversations(&self, all: &mut [ConversationSummary]) -> Result<()> {
        if all.iter().all(|one| one.product.is_none()) {
            return Ok(());
        }
        let places = self.places()?;
        for one in all {
            let several = one
                .product
                .as_deref()
                .is_some_and(|name| places.named.get(name).is_some_and(|many| *many > 1));
            let place = if several {
                let found = self.index()?.conversation(&one.reference.id)?;
                found.and_then(|it| it.more).map(|more| more.place)
            } else {
                None
            };
            one.repository = places.of_conversation(one.product.as_deref(), place.as_ref());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_of_a_page_says_the_repository() {
        for (url, container, repository) in [
            (
                "https://github.com/acme/shop/issues/7",
                Some("acme/shop"),
                "github.com/acme/shop",
            ),
            (
                "https://github.com/Acme/Shop/pull/7/",
                Some("acme/shop"),
                "github.com/Acme/Shop",
            ),
            (
                "https://forge.test:8443/git/acme/shop/pulls/7",
                Some("acme/shop"),
                "forge.test:8443/git/acme/shop",
            ),
            (
                "https://gitlab.test/a/b/shop/-/merge_requests/7",
                None,
                "gitlab.test/a/b/shop",
            ),
            (
                "https://u:hunter2@github.com/acme/shop/issues/7",
                None,
                "github.com/acme/shop",
            ),
        ] {
            assert_eq!(
                of_page(url, container).as_deref(),
                Some(repository),
                "{url}"
            );
        }
        for (url, container) in [
            ("https://jira.example.com/browse/SHOP-7", Some("SHOP")),
            ("https://tracker.test/projects/shop/issues/7", Some("shop")),
            (
                "https://tracker.test/projects/shop/issues/7",
                Some("Shop project"),
            ),
            ("https://github.com/acme/shop/issues/7", Some("acme/other")),
            ("https://tracker.test/issues/7", None),
            ("https://tracker.test/shop/issues/7", None),
            ("github.com/acme/shop/issues/7", None),
        ] {
            assert_eq!(of_page(url, container), None, "{url}");
        }
    }
}
