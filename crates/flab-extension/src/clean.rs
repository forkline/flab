//! What a stranger wrote, before a person sees it.

/// Replaces what a terminal or a page could obey, what turns the direction of a text, and what
/// nobody can see. `has_lines` keeps line breaks and tabs.
pub fn clean(text: &str, has_lines: bool) -> String {
    let obeys = |c: char| {
        if has_lines && matches!(c, '\n' | '\t') {
            return false;
        }
        c.is_control()
            || matches!(c,
                '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    text.replace(obeys, "\u{fffd}")
}
