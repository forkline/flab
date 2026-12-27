//! The formats of the files in a Flab repository, for the agent of a conversation that works there.
//! See `docs/decisions/0055-where-a-conversation-works.md#your-flab-repository`.
//!
//! The examples are those of `examples/` and of the docs, and a test checks each of them.

use flab_runner::talk::{self, Place};

use crate::agent::part_of;
use crate::{Error, Part, Result, TalkAgent};

/// What the guides are about, as the operation takes it.
pub const DEFINITIONS: [&str; 3] = ["factory", "checks", "automation"];

/// A file of an example by its path in a Flab repository, and its text.
type File = (&'static str, &'static str);

const FACTORY: &[File] = &[
    (
        "factories/feature/factory.yaml",
        include_str!("../../../examples/factories/feature/factory.yaml"),
    ),
    (
        "factories/feature/workers/builder.md",
        include_str!("../../../examples/factories/feature/workers/builder.md"),
    ),
    (
        "factories/feature/workers/reviewer.md",
        include_str!("../../../examples/factories/feature/workers/reviewer.md"),
    ),
];
const CHECKS: &[File] = &[(
    "products/billing/product.yaml",
    include_str!("definition_guide/product-checks.yaml"),
)];
const AUTOMATION: &[File] = &[(
    "products/billing/product.yaml",
    include_str!("definition_guide/product-automation.yaml"),
)];
/// Where a guide gets its files.
const FILES: &str = "<!-- files -->";

/// The guide about one of [`DEFINITIONS`], with `program` as the `flab` that checks.
fn guide(about: &str, program: &str) -> Option<String> {
    let (words, files) = match about {
        "factory" => (include_str!("definition_guide/factory.md"), FACTORY),
        "checks" => (include_str!("definition_guide/checks.md"), CHECKS),
        "automation" => (include_str!("definition_guide/automation.md"), AUTOMATION),
        _ => return None,
    };
    let shown: Vec<_> = files
        .iter()
        .map(|(path, text)| fenced(path, text))
        .collect();
    let words = words.replace("{program}", program);
    Some(words.replacen(FILES, &shown.join("\n\n"), 1))
}

fn fenced(path: &str, text: &str) -> String {
    let ending = path.rsplit('.').next().unwrap_or_default();
    // A worker begins with the same line that ends its block in some places, so three are enough.
    format!("`{path}`\n\n```{ending}\n{}\n```", text.trim_end())
}

impl TalkAgent<'_> {
    /// Whether the conversation works in the person's Flab repository, where these files are.
    pub fn in_flab_repository(&self) -> bool {
        matches!(
            talk::inspect(&self.dir).map(|report| report.place),
            Ok(Place::Folder { flab: true, .. })
        )
    }

    /// The format of a factory, of a product's checks or of an automation, with good practice.
    pub fn definition_guide(&self, about: &str) -> Result<Part> {
        let result = self.guide_about(about);
        self.recorded("definition_guide", Some(about), result)
    }

    fn guide_about(&self, about: &str) -> Result<Part> {
        if !self.in_flab_repository() {
            let message = "only a conversation in the Flab repository has this";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let program = self.core.program_in_shell();
        let guide = guide(about, &program).ok_or_else(|| {
            let known = DEFINITIONS.join("`, `");
            Error::Invalid(format!(
                "there is no guide about {about:?}. There is: `{known}`"
            ))
        })?;
        Ok(part_of(guide.trim(), 0))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::*;

    /// The files that a guide shows: each block, and the line with its path above it.
    fn shown(guide: &str) -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        let mut lines = guide.lines();
        let mut before = "";
        while let Some(line) = lines.next() {
            if line.starts_with("```") {
                let path = before
                    .strip_prefix('`')
                    .and_then(|path| path.strip_suffix('`'))
                    .unwrap_or_else(|| {
                        panic!("a block without a path, so nothing checks it: {line}")
                    });
                let block: Vec<_> = lines.by_ref().take_while(|line| *line != "```").collect();
                files.insert(path.to_owned(), block.join("\n") + "\n");
            }
            if !line.is_empty() {
                before = line;
            }
        }
        files
    }

    #[test]
    fn every_example_in_the_guides_passes_the_check() {
        let factory = shown(&guide("factory", "flab").unwrap());
        assert_eq!(factory.len(), FACTORY.len());
        for about in DEFINITIONS {
            let mut files = shown(&guide(about, "flab").unwrap());
            assert!(!files.is_empty(), "{about}");
            // A product names a factory, which has to be there.
            for (path, text) in &factory {
                files.entry(path.clone()).or_insert_with(|| text.clone());
            }
            let repository = tempfile::tempdir().unwrap();
            for (path, text) in &files {
                let file = repository.path().join(path);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            let report = flab_factory::check(repository.path());
            assert_eq!(report.problems, [], "{about}");
            assert_eq!(report.factories, 1, "{about}");
        }
    }

    #[test]
    fn each_guide_fits_in_one_answer_and_says_how_to_check() {
        for about in DEFINITIONS {
            let guide = guide(about, "/opt/flab").unwrap();
            assert_eq!(part_of(&guide, 0).next, None, "{about}");
            assert!(guide.contains("/opt/flab check ."), "{about}");
            assert!(
                !guide.contains("{program}") && !guide.contains(FILES),
                "{about}"
            );
        }
        assert_eq!(guide("tool", "flab"), None);
    }
}
