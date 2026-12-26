//! Finds the line of a source from a place in the code that was built from it.

use serde::Deserialize;

/// The parts of a source map that say which line of which file something came from.
#[derive(Deserialize)]
pub struct SourceMap {
    sources: Vec<Option<String>>,
    mappings: String,
}

impl SourceMap {
    pub fn parse(json: &[u8]) -> Option<Self> {
        serde_json::from_slice(json).ok()
    }

    /// The file and the line of a place in the built code. All numbers count from 1, as in the stack
    /// of an error.
    pub fn original(&self, line: usize, column: usize) -> Option<(&str, usize)> {
        self.first(&[(line, column)])
    }

    /// The first of some places that has a source. The map is read once for all of them, because it
    /// can be large.
    pub(crate) fn first(&self, places: &[(usize, usize)]) -> Option<(&str, usize)> {
        let last = places.iter().map(|(line, _)| *line).max()?;
        let mut found = vec![None; places.len()];
        // The source and its line go on from one line of the map to the next, so all of it is read.
        let (mut source, mut original) = (0i64, 0i64);
        for (number, segments) in (1..=last).zip(self.mappings.split(';')) {
            let mut at = 0i64;
            for segment in segments.split(',').filter(|segment| !segment.is_empty()) {
                let numbers = decode(segment)?;
                at = at.checked_add(*numbers.first()?)?;
                if let [_, by_source, by_line, ..] = numbers[..] {
                    source = source.checked_add(by_source)?;
                    original = original.checked_add(by_line)?;
                }
                for ((line, column), found) in places.iter().zip(&mut found) {
                    if number == *line && usize::try_from(at).is_ok_and(|at| at < *column) {
                        *found = (numbers.len() > 1).then_some((source, original));
                    }
                }
            }
        }
        found.into_iter().flatten().find_map(|(source, original)| {
            let source = self.sources.get(usize::try_from(source).ok()?)?;
            Some((source.as_deref()?, usize::try_from(original).ok()? + 1))
        })
    }
}

/// Numbers written in base 64 with five bits each, the lowest first.
fn decode(segment: &str) -> Option<Vec<i64>> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut numbers = Vec::new();
    let (mut number, mut shift) = (0i64, 0);
    for byte in segment.bytes() {
        let digit = LETTERS.iter().position(|letter| *letter == byte)? as i64;
        // More than any file has.
        if shift > 40 {
            return None;
        }
        number |= (digit & 31) << shift;
        shift += 5;
        if digit & 32 == 0 {
            let value = number >> 1;
            numbers.push(if number & 1 == 1 { -value } else { value });
            (number, shift) = (0, 0);
        }
    }
    (shift == 0).then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(decode("AAgBC"), Some(vec![0, 0, 16, 1]));
        assert_eq!(decode("D"), Some(vec![-1]));
        for broken in ["g", "!", "gggggggggggggA"] {
            assert_eq!(decode(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_place_leads_to_its_source() {
        // Line 1: from a.ts, line 1. Line 2: column 0 from b.ts, line 3, and column 8 from line 4.
        let json = br#"{"sources": ["a.ts", "b.ts"], "mappings": "AAAA;ACEA,QACA"}"#;
        let map = SourceMap::parse(json).unwrap();
        for (line, column, expected) in [
            (1, 1, Some(("a.ts", 1))),
            (1, 90, Some(("a.ts", 1))),
            (2, 1, Some(("b.ts", 3))),
            (2, 8, Some(("b.ts", 3))),
            (2, 9, Some(("b.ts", 4))),
            (3, 1, None),
            (0, 1, None),
            (1, 0, None),
        ] {
            assert_eq!(map.original(line, column), expected, "{line}:{column}");
        }
        assert!(SourceMap::parse(b"{").is_none());
        let broken = br#"{"sources": [], "mappings": "AAAA"}"#;
        assert_eq!(SourceMap::parse(broken).unwrap().original(1, 1), None);
    }
}
