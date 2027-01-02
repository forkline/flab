//! The title of a conversation, as text: yours, the engine's or your first message. See
//! `docs/decisions/0061-a-conversation.md`.

use crate::models::one_line;

/// As long as other titles in Flab can be.
const LONGEST: usize = 200;
/// About as much as the short form of a message has.
const SHORT: usize = 80;
/// Less than this says too little alone, so the next line comes along.
const FEW: usize = 20;
/// As long as the name of a commit or a branch should be.
const NAME: usize = 60;

/// Yours or the engine's, as a title: one line, without what can't be seen, cut at a word if it is
/// long. Nothing if nothing is left.
pub(super) fn short(text: &str) -> Option<String> {
    cut(one_line(text, LONGEST), LONGEST)
}

/// The short form of a message: its first line that says something, and more only while that is
/// very short.
pub(super) fn of_message(text: &str) -> Option<String> {
    let mut title = String::new();
    for line in lines(text) {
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

/// A short name from the first line of a message that says something, and never more than that line:
/// its first sentence, or the beginning of that, where it is long.
pub(super) fn name_of(text: &str) -> Option<String> {
    let line = lines(text).next()?;
    let signs = line.char_indices();
    let ends = signs.filter(|(at, sign)| {
        matches!(sign, '.' | '!' | '?' | ';' | ':')
            && line[at + 1..].starts_with(' ')
            && line[..*at].chars().count() >= FEW
    });
    let end = ends.map(|(at, _)| at).next().unwrap_or(line.len());
    let sentence = line[..end].trim_end_matches('.');
    // Three dots say that something follows.
    let sentence = match line[..end].ends_with("..") {
        true => &line[..end],
        false => sentence,
    };
    if sentence.chars().count() <= NAME {
        return (!sentence.is_empty()).then(|| sentence.to_owned());
    }
    // A part up to a comma is whole in itself, unlike one that ends at any word.
    let commas = sentence.match_indices(", ").map(|(at, _)| &sentence[..at]);
    let fits = |part: &&str| (FEW..=NAME).contains(&part.chars().count());
    match commas.filter(fits).last() {
        Some(part) => Some(part.to_owned()),
        None => cut(sentence.to_owned(), NAME),
    }
}

/// The lines of a message that say something, as a title has them. Where none does, as in a message
/// of only a fence, the first line that isn't empty.
fn lines(text: &str) -> impl Iterator<Item = String> {
    let lines = text.lines().map(str::trim_start);
    let lines = lines.filter(|line| !is_fence(line)).map(unmarked);
    let mut said = lines.filter_map(shown).peekable();
    let none = said.peek().is_none();
    let fence = none.then(|| text.lines().find_map(shown)).flatten();
    said.chain(fence)
}

fn shown(line: &str) -> Option<String> {
    Some(one_line(line, SHORT)).filter(|line| !line.is_empty())
}

/// A line that only opens or closes a block of code says nothing. With more backticks after the
/// first ones, it is code within a line.
fn is_fence(line: &str) -> bool {
    let Some(sign @ ('`' | '~')) = line.chars().next() else {
        return false;
    };
    let after = line.trim_start_matches(sign);
    line.len() - after.len() >= 3 && !after.contains('`')
}

/// The marks of a heading in Markdown say nothing. A space follows them, unlike the `#` of `#318`.
fn unmarked(line: &str) -> &str {
    let after = line.trim_start_matches('#');
    match after.starts_with(char::is_whitespace) {
        true => after.trim_start(),
        false => line,
    }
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
        assert_eq!(name_of("## Hi\nRound the totals").as_deref(), Some("Hi"));
        assert_eq!(of_message(" \n\u{200b}\n"), None);
    }

    #[test]
    fn a_name_is_the_first_sentence_or_the_beginning_of_a_long_one() {
        let name = |text: &str| name_of(text).unwrap_or_default();
        let off = "The total on a receipt is off by a cent";
        assert_eq!(name(&format!("{off}. Find out why, and fix it.")), off);
        assert_eq!(name(&format!("{off}.")), off);
        assert_eq!(
            name("Is the total of a receipt right? I doubt it"),
            "Is the total of a receipt right"
        );
        // Too little alone.
        assert_eq!(name("Hi. Round the totals."), "Hi. Round the totals");
        assert_eq!(name("Use v1.2 of the library"), "Use v1.2 of the library");
        assert_eq!(name("Round the totals..."), "Round the totals...");
        let long =
            "Round the totals of a receipt once, at the end, because a sum of rounded lines is off";
        assert_eq!(name(long), "Round the totals of a receipt once, at the end");
        assert_eq!(
            name("Round the totals of all receipts at the end and not for each of their lines"),
            "Round the totals of all receipts at the end and not for…"
        );
        assert_eq!(name("."), "");
    }

    #[test]
    fn a_fence_is_passed_over_and_a_message_of_only_that_still_has_a_title() {
        let code = "```rust\nfn total()\n```";
        assert_eq!(name_of(code).as_deref(), Some("fn total()"));
        assert_eq!(message("~~~\nboom\n~~~"), "boom");
        assert_eq!(message("```ls```"), "```ls```");
        assert_eq!(name_of("```ls``` fails").as_deref(), Some("```ls``` fails"));
        assert_eq!(message("\n```rust\n```"), "```rust");
        assert_eq!(name_of(" \n```\n").as_deref(), Some("```"));
        assert_eq!(message("# \n"), "#");
    }

    #[test]
    fn only_the_marks_of_a_heading_are_left_out() {
        assert_eq!(message("#318 rounding"), "#318 rounding");
        assert_eq!(name_of("  ### Rounding").as_deref(), Some("Rounding"));
        assert_eq!(message("#!/bin/sh fails"), "#!/bin/sh fails");
    }

    #[test]
    fn a_long_title_is_cut_at_a_word_and_only_then_says_that_there_is_more() {
        let long = "word ".repeat(100);
        assert_eq!(message(&long), format!("{}word…", "word ".repeat(15)));
        // What is named after it is shorter.
        let name = Some(format!("{}word…", "word ".repeat(11)));
        assert_eq!(name_of(&long), name);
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
