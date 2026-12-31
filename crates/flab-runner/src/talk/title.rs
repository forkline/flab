//! The title of a conversation, as text: yours, the engine's or your first message. See
//! `docs/decisions/0061-a-conversation.md`.

use crate::models::one_line;

/// As long as other titles in Flab can be.
const LONGEST: usize = 200;
/// About as much as the short form of a message has.
const SHORT: usize = 80;
/// Less than this says too little alone, so the next line comes along.
const FEW: usize = 20;

/// Yours or the engine's, as a title: one line, without what can't be seen, cut at a word if it is
/// long. Nothing if nothing is left.
pub(super) fn short(text: &str) -> Option<String> {
    cut(one_line(text, LONGEST), LONGEST)
}

/// The short form of a message: its first line that says something, and more only while that is
/// very short.
pub(super) fn of_message(text: &str) -> Option<String> {
    let mut title = String::new();
    for line in text.lines().map(unmarked) {
        // A line that only opens or closes a block of code says nothing.
        let fence = line.starts_with("```") || line.starts_with("~~~");
        if fence && !line.trim_end().contains(' ') {
            continue;
        }
        let line = one_line(line, SHORT);
        if line.is_empty() {
            continue;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title += &line;
        if title.chars().count() >= FEW {
            break;
        }
    }
    cut(title, SHORT)
}

/// Only the first line of a message that says something, so never more than that.
pub(super) fn first_line(text: &str) -> Option<String> {
    let mut lines = text.lines().map(|line| one_line(unmarked(line), SHORT));
    cut(lines.find(|line| !line.is_empty())?, SHORT)
}

/// The marks of a heading in Markdown say nothing.
fn unmarked(line: &str) -> &str {
    line.trim_start_matches(|c: char| c == '#' || c.is_whitespace())
}

fn cut(mut line: String, longest: usize) -> Option<String> {
    if line.chars().count() > longest {
        // One less, for the mark that says that there is more.
        let (end, next) = line.char_indices().nth(longest - 1)?;
        let whole = &line[..end];
        let words = match whole.rsplit_once(' ') {
            // Rather a part of a word than hardly anything, such as before a long address.
            Some((words, _)) if next != ' ' && words.len() >= whole.len() / 2 => words,
            _ => whole,
        };
        line = format!("{}…", words.trim_end());
    }
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(text: &str) -> String {
        of_message(text).unwrap_or_default()
    }

    #[test]
    fn a_title_is_one_line_with_nothing_that_cannot_be_seen() {
        let short = |text| short(text).unwrap_or_default();
        assert_eq!(
            short(" Round\nthe totals\r\n\tonce "),
            "Round the totals once"
        );
        assert_eq!(short("#318 rounding"), "#318 rounding");
        let moved = "Safe\u{1b}[2J \u{202e}txt\u{2066}.\u{61c}exe\u{200b}\u{2028}now";
        assert_eq!(short(moved), "Safe [2J txt.exe now");
        assert_eq!(short(" \n\u{feff}\u{200b} "), "");
    }

    #[test]
    fn a_message_gives_its_first_line_and_more_only_while_that_is_very_short() {
        let first = "Round the totals of receipts";
        assert_eq!(message(&format!("## {first}\nThey are off.")), first);
        assert_eq!(message("\n# \n\u{200b}\n  Fix it"), "Fix it");
        assert_eq!(
            message("Hi\n\nPlease round the totals.\nAnd test it."),
            "Hi Please round the totals."
        );
        assert_eq!(
            message("Look:\n```rust\nfn total(cents: u64)\n```\nIt is off."),
            "Look: fn total(cents: u64)"
        );
        assert_eq!(message("```\nboom\n```"), "boom");
        assert_eq!(
            message("Do these:\n- round totals\n- print receipts"),
            "Do these: - round totals"
        );
        assert_eq!(first_line("## Hi\nRound the totals").as_deref(), Some("Hi"));
        assert_eq!(of_message(" \n```\n"), None);
    }

    #[test]
    fn a_long_title_is_cut_at_a_word_and_only_then_says_that_there_is_more() {
        let long = "word ".repeat(100);
        assert_eq!(message(&long), format!("{}word…", "word ".repeat(15)));
        assert_eq!(first_line(&long), of_message(&long));
        // Yours and the engine's can be longer.
        assert_eq!(short(&long), Some(format!("{}word…", "word ".repeat(39))));
        // Just as long as it can be, so nothing is cut.
        let whole = "ü".repeat(SHORT);
        assert_eq!(message(&whole), whole);
        // A word that ends right where it is cut stays.
        let ends = format!("{} b more", "a".repeat(SHORT - 3));
        assert_eq!(message(&ends), format!("{} b…", "a".repeat(SHORT - 3)));
        // Before a very long word, a part of it says more than the little before it.
        let address = format!("See {}", "x".repeat(10_000));
        assert_eq!(message(&address), format!("See {}…", "x".repeat(SHORT - 5)));
    }
}
