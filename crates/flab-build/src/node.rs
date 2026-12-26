//! The modules of Node that an extension can import, because Flab's engine answers for them. A build of
//! an extension leaves these imports as they are. A tool's page gets none of it.

/// The engine's own list, one name in each line.
const NAMES: &str = include_str!("../../flab-extension/src/sandbox/node/modules.txt");

/// Whether this import, in an extension, is answered by the engine: `node:buffer`, or `buffer`.
pub fn is_in_the_engine(specifier: &str) -> bool {
    let name = specifier.strip_prefix("node:").unwrap_or(specifier);
    NAMES.lines().any(|it| it == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_imports_are_the_engines() {
        for name in ["node:buffer", "buffer", "stream/web", "node:fs/promises"] {
            assert!(is_in_the_engine(name), "{name}");
        }
        for name in ["node:nope", "./buffer", "lodash", "buffer/", "node:", ""] {
            assert!(!is_in_the_engine(name), "{name}");
        }
    }
}
