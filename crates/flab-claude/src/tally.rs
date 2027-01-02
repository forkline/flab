//! Tokens and cost. Claude Code counts from its start, and Flab wants the tokens of each turn and
//! what the session cost so far, also over several processes.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Input, output, read from the cache and written to it, under these names in `modelUsage` and in
/// `usage`.
const COUNTS: [(&str, &str); 4] = [
    ("inputTokens", "input_tokens"),
    ("outputTokens", "output_tokens"),
    ("cacheReadInputTokens", "cache_read_input_tokens"),
    ("cacheCreationInputTokens", "cache_creation_input_tokens"),
];

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Sum {
    tokens: [u64; 4],
    /// In USD, at list price.
    pub cost: f64,
}

/// What the file of a session is called in which [`Tally`] keeps its sum.
pub fn file_of(session: &str) -> String {
    format!("claude-{session}.json")
}

/// Whether this is what such a file holds, and nothing else.
pub fn is_sum(bytes: &[u8]) -> bool {
    let Ok(Value::Object(all)) = serde_json::from_slice(bytes) else {
        return false;
    };
    all.len() == 2 && serde_json::from_value::<Sum>(Value::Object(all)).is_ok()
}

/// The tokens of one turn, in ACP's fields.
#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub total: u64,
}

pub struct Tally {
    /// Where the sum survives this process.
    file: Option<PathBuf>,
    /// The session was there before this process.
    resumed: bool,
    /// All that the session used up to the latest result.
    sum: Option<Sum>,
    /// What this process reported last, and what has to be added to it.
    process: Option<(Sum, Sum)>,
}

impl Tally {
    pub fn new(file: Option<PathBuf>, resumed: bool) -> Self {
        let kept = file.as_ref().filter(|_| resumed);
        let kept = kept.and_then(|file| fs::read(file).ok());
        let sum = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            resumed,
            sum,
            process: None,
        }
    }

    /// For a copy of the session whose sum is in `from`, which counts on from there.
    pub fn of_copy(file: Option<PathBuf>, from: Option<PathBuf>) -> Self {
        let mut tally = Self::new(from, true);
        tally.file = file;
        tally
    }

    /// From the `result` of a turn. Returns its tokens and the cost of the session.
    pub fn add(&mut self, result: &Value) -> (Tokens, f64) {
        let count = |from: &Value, name: &str| from[name].as_u64().unwrap_or(0);
        let turn = COUNTS.map(|(_, name)| count(&result["usage"], name));
        let mut reported = Sum {
            tokens: [0; 4],
            cost: result["total_cost_usd"].as_f64().unwrap_or(0.0).max(0.0),
        };
        for model in result["modelUsage"].as_object().into_iter().flatten() {
            for (sum, (name, _)) in reported.tokens.iter_mut().zip(COUNTS) {
                *sum = sum.saturating_add(count(model.1, name));
            }
        }
        let (before, offset) = self.process.unwrap_or_else(|| {
            let Some(kept) = self.sum else {
                // Without what was kept, only the turn's own numbers are surely of this turn.
                let tokens = std::array::from_fn(|i| reported.tokens[i].saturating_sub(turn[i]));
                let cost = 0.0;
                let before = Sum { tokens, cost };
                return (
                    if self.resumed { before } else { Sum::default() },
                    Sum::default(),
                );
            };
            // Claude Code 2.1.358 takes the earlier numbers along when it resumes. Its
            // documentation says that they start again. So look which it was.
            let carried = reported.cost >= kept.cost
                && (0..4).all(|i| reported.tokens[i].saturating_sub(turn[i]) >= kept.tokens[i]);
            if carried {
                (kept, Sum::default())
            } else {
                (Sum::default(), kept)
            }
        });
        let used: [u64; 4] =
            std::array::from_fn(|i| reported.tokens[i].saturating_sub(before.tokens[i]));
        let sum = Sum {
            tokens: std::array::from_fn(|i| reported.tokens[i].saturating_add(offset.tokens[i])),
            cost: reported.cost + offset.cost,
        };
        self.process = Some((reported, offset));
        self.sum = Some(sum);
        self.keep(sum);
        let tokens = Tokens {
            input: used[0],
            output: used[1],
            total: used.iter().fold(0, |all, one| all.saturating_add(*one)),
        };
        (tokens, sum.cost)
    }

    fn keep(&self, sum: Sum) {
        let Some(file) = &self.file else { return };
        let json = serde_json::to_vec(&sum).expect("numbers are valid JSON");
        let new = file.with_extension("new");
        if let Err(error) = fs::write(&new, json).and_then(|()| fs::rename(&new, file)) {
            eprintln!("flab claude-acp: the cost so far can't be kept: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn result(cost: f64, all: [u64; 2], turn: [u64; 2]) -> Value {
        json!({
            "total_cost_usd": cost,
            "usage": {"input_tokens": turn[0], "output_tokens": turn[1]},
            "modelUsage": {"m": {"inputTokens": all[0], "outputTokens": all[1]}},
        })
    }

    #[test]
    fn only_what_is_kept_here_counts_as_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(file_of("abc"));
        Tally::new(Some(file.clone()), false).add(&result(0.5, [10, 5], [10, 5]));
        assert!(is_sum(&fs::read(file).unwrap()));
        for other in [
            "",
            "{}",
            "[1,2]",
            r#"{"cost":1.0}"#,
            r#"{"tokens":[1,2,3],"cost":1.0}"#,
            r#"{"tokens":[1,2,3,4],"cost":1.0,"note":"mine"}"#,
        ] {
            assert!(!is_sum(other.as_bytes()), "{other}");
        }
    }

    #[test]
    fn a_resumed_process_adds_up_whether_it_brings_the_earlier_numbers_or_not() {
        let dir = std::env::temp_dir().join(format!("flab-tally-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for carried in [true, false] {
            let file = dir.join(format!("{carried}.json"));
            let mut first = Tally::new(Some(file.clone()), false);
            first.add(&result(1.0, [10, 5], [10, 5]));
            let (tokens, cost) = first.add(&result(1.5, [30, 6], [20, 1]));
            assert_eq!((tokens.input, tokens.output, cost), (20, 1, 1.5));
            let mut second = Tally::new(Some(file), true);
            let next = if carried {
                result(1.75, [33, 8], [3, 2])
            } else {
                result(0.25, [3, 2], [3, 2])
            };
            let (tokens, cost) = second.add(&next);
            assert_eq!((tokens.input, tokens.output, tokens.total), (3, 2, 5));
            assert!((cost - 1.75).abs() < 1e-9, "{cost}");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
