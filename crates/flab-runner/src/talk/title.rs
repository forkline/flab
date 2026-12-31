//! The title of a conversation, as text: yours, the engine's or your first message. See
//! `docs/decisions/0061-a-conversation.md`.

use flab_factory::is_unseen;

/// As long as other titles in Flab can be.
const LONGEST: usize = 200;

/// A text on one line, without what can't be seen, and cut at a word if it is long. Nothing if
/// nothing is left. It can be anybody's: a person's, a program's or a model's.
pub(super) fn short(text: &str) -> Option<String> {
    // The marks of a heading in Markdown say nothing.
    let text = text.trim_start_matches(|c: char| c == '#' || c.is_whitespace());
    let words = text.split(|c: char| c.is_whitespace() || c.is_control());
    let mut line = String::new();
    for word in words {
        let mut seen = word.chars().filter(|&c| !is_unseen(c)).peekable();
        if seen.peek().is_none() {
            continue;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.extend(seen.take(LONGEST + 1));
        // A message can be very long, and no more than this is shown.
        if line.len() > 4 * LONGEST {
            break;
        }
    }
    if line.chars().count() > LONGEST {
        // One less, for the mark that says that there is more.
        let (end, next) = line.char_indices().nth(LONGEST - 1)?;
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

    #[test]
    fn a_title_is_one_line_with_nothing_that_cannot_be_seen() {
        let short = |text| short(text).unwrap_or_default();
        assert_eq!(
            short("## Round\nthe totals\r\n\tonce"),
            "Round the totals once"
        );
        assert_eq!(short("  # \n\nRound #318"), "Round #318");
        let moved = "Safe\u{1b}[2J \u{202e}txt\u{2066}.\u{61c}exe\u{200b}\u{2028}now";
        assert_eq!(short(moved), "Safe [2J txt.exe now");
        assert_eq!(short(" \n\u{feff}\u{200b} "), "");
    }

    #[test]
    fn a_long_title_is_cut_at_a_word_and_says_as_much_as_fits() {
        let long = "word ".repeat(100);
        let title = short(&long).unwrap();
        assert_eq!(title, format!("{}word…", "word ".repeat(39)));
        assert!(title.chars().count() <= LONGEST);
        // Just as long as it can be, so nothing is cut.
        let whole = "ü".repeat(LONGEST);
        assert_eq!(short(&whole), Some(whole.clone()));
        // A word that ends right where it is cut stays.
        let ends = format!("{} b more", "a".repeat(LONGEST - 3));
        assert_eq!(
            short(&ends),
            Some(format!("{} b…", "a".repeat(LONGEST - 3)))
        );
        // Before a very long word, a part of it says more than the little before it.
        let address = format!("See {}", "x".repeat(10_000));
        let title = short(&address).unwrap();
        assert_eq!(title, format!("See {}…", "x".repeat(LONGEST - 5)));
    }
}
