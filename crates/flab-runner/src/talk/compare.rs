//! What changed in a file, line by line, when an engine sends the whole text from before and after.
//!
//! The same two texts always give the same lines, because an index that is made again has to say the
//! same as before. So nothing here depends on how long it takes.

/// With more changed lines than this, it isn't worth finding out which ones stayed.
const MOST_CHANGES: usize = 1000;
/// How many lines around a change are shown.
const AROUND: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    Same(&'a str),
    Removed(&'a str),
    Added(&'a str),
}

/// Two texts, compared.
#[derive(Debug)]
pub struct Compared<'a> {
    lines: Vec<Line<'a>>,
    is_new: bool,
}

/// Without `old`, the file is new.
pub fn compare<'a>(old: Option<&'a str>, new: &'a str) -> Compared<'a> {
    let is_new = old.is_none();
    let old: Vec<_> = old.unwrap_or_default().split_inclusive('\n').collect();
    let new: Vec<_> = new.split_inclusive('\n').collect();
    let start = count_same(old.iter().zip(&new));
    let (first, old) = old.split_at(start);
    let new = &new[start..];
    let end = count_same(old.iter().rev().zip(new.iter().rev()));
    let (old, last) = old.split_at(old.len() - end);
    let new = &new[..new.len() - end];
    let mut lines: Vec<_> = first.iter().copied().map(Line::Same).collect();
    lines.extend(middle(old, new));
    lines.extend(last.iter().copied().map(Line::Same));
    Compared { lines, is_new }
}

fn count_same<'a>(pairs: impl Iterator<Item = (&'a &'a str, &'a &'a str)>) -> usize {
    pairs.take_while(|(old, new)| old == new).count()
}

/// The fewest changes that lead from one to the other, found as Eugene Myers described it in 1986.
fn middle<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<Line<'a>> {
    let most = (old.len() + new.len()).min(MOST_CHANGES);
    // For each number of changes: how far in `old` one can get on each diagonal.
    let mut tries: Vec<Vec<usize>> = Vec::new();
    // `reached[diagonal + most + 1]`, where a diagonal is the place in `old` minus the one in `new`.
    let mut reached = vec![0; 2 * most + 3];
    let at = |diagonal: isize| usize::try_from(diagonal + most as isize + 1).expect("in range");
    // Whether the best way to this diagonal adds a line, and doesn't remove one.
    let adds = |reached: &[usize], diagonal: isize, changes: isize| {
        diagonal == -changes
            || (diagonal != changes && reached[at(diagonal - 1)] < reached[at(diagonal + 1)])
    };
    let place = |x: usize, diagonal: isize| usize::try_from(x as isize - diagonal).ok();
    for changes in 0..=most as isize {
        tries.push(reached.clone());
        for diagonal in (-changes..=changes).step_by(2) {
            let mut x = if adds(&reached, diagonal, changes) {
                reached[at(diagonal + 1)]
            } else {
                reached[at(diagonal - 1)] + 1
            };
            let Some(mut y) = place(x, diagonal) else {
                continue;
            };
            while x < old.len() && y < new.len() && old[x] == new[y] {
                (x, y) = (x + 1, y + 1);
            }
            reached[at(diagonal)] = x;
            if x < old.len() || y < new.len() {
                continue;
            }
            // Found. Goes back the same way.
            let mut lines = Vec::new();
            let (mut x, mut y) = (old.len(), new.len());
            for (changes, reached) in tries.iter().enumerate().rev() {
                let diagonal = x as isize - y as isize;
                let add = adds(reached, diagonal, changes as isize);
                let before = if add { diagonal + 1 } else { diagonal - 1 };
                let (from_x, from_y) = if changes == 0 {
                    (0, 0)
                } else {
                    let x = reached[at(before)];
                    (x, place(x, before).unwrap_or_default())
                };
                while x > from_x && y > from_y {
                    (x, y) = (x - 1, y - 1);
                    lines.push(Line::Same(old[x]));
                }
                if changes > 0 {
                    lines.push(if add {
                        Line::Added(new[from_y])
                    } else {
                        Line::Removed(old[from_x])
                    });
                }
                (x, y) = (from_x, from_y);
            }
            lines.reverse();
            return lines;
        }
    }
    let old = old.iter().copied().map(Line::Removed);
    old.chain(new.iter().copied().map(Line::Added)).collect()
}

impl Compared<'_> {
    /// How many lines were added and removed.
    pub fn count(&self) -> (usize, usize) {
        let count = |wanted: fn(&Line) -> bool| self.lines.iter().filter(|one| wanted(one)).count();
        (
            count(|line| matches!(line, Line::Added(_))),
            count(|line| matches!(line, Line::Removed(_))),
        )
    }

    /// As Git writes it. `path` is only shown.
    pub fn patch(&self, path: &str) -> String {
        // A line break in a name must not look like a line of the patch.
        let path = path.replace(char::is_control, "\u{fffd}");
        let mut patch = format!("diff --git a/{path} b/{path}\n");
        if self.is_new {
            patch += "new file mode 100644\n--- /dev/null\n";
        } else {
            patch += &format!("--- a/{path}\n");
        }
        patch += &format!("+++ b/{path}\n");
        let is_change = |line: &Line| !matches!(line, Line::Same(_));
        let changes: Vec<_> = (0..self.lines.len())
            .filter(|at| is_change(&self.lines[*at]))
            .collect();
        let near = |a: &usize, b: &usize| b - a <= 2 * AROUND + 1;
        // The numbers of the lines before the current part.
        let (mut done, mut old, mut new) = (0, 0, 0);
        for part in changes.chunk_by(near) {
            let start = part[0].saturating_sub(AROUND);
            let end = (part[part.len() - 1] + AROUND + 1).min(self.lines.len());
            old += start - done;
            new += start - done;
            let lines = &self.lines[start..end];
            let count = |wanted: fn(&Line) -> bool| lines.iter().filter(|one| wanted(one)).count();
            let in_old = count(|line| !matches!(line, Line::Added(_)));
            let in_new = count(|line| !matches!(line, Line::Removed(_)));
            // Git names the line before, if there are none.
            let first = |before: usize, lines: usize| before + usize::from(lines > 0);
            let (from, to) = (first(old, in_old), first(new, in_new));
            patch += &format!("@@ -{from},{in_old} +{to},{in_new} @@\n");
            for line in lines {
                let (mark, text) = match line {
                    Line::Same(text) => (' ', text),
                    Line::Removed(text) => ('-', text),
                    Line::Added(text) => ('+', text),
                };
                patch.push(mark);
                patch += text;
                if !text.ends_with('\n') {
                    patch += "\n\\ No newline at end of file\n";
                }
            }
            old += in_old;
            new += in_new;
            done = end;
        }
        patch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(old: &str, new: &str) -> (usize, usize) {
        let compared = compare(Some(old), new);
        // Whatever it found, it has to lead from one to the other.
        let side = |left_out: fn(&Line) -> bool| {
            let lines = compared.lines.iter().filter(|line| !left_out(line));
            let lines = lines.map(|line| match line {
                Line::Same(text) | Line::Removed(text) | Line::Added(text) => *text,
            });
            lines.collect::<String>()
        };
        assert_eq!(side(|line| matches!(line, Line::Added(_))), old);
        assert_eq!(side(|line| matches!(line, Line::Removed(_))), new);
        compared.count()
    }

    #[test]
    fn it_finds_the_fewest_changes() {
        assert_eq!(counts("a\nb\nc\n", "a\nb\nc\n"), (0, 0));
        assert_eq!(counts("a\nb\nc\n", "a\nx\nc\n"), (1, 1));
        assert_eq!(counts("a\nb\nc\nd\ne\n", "b\nc\nx\ne\ny\n"), (2, 2));
        assert_eq!(counts("", "a\nb"), (2, 0));
        assert_eq!(counts("a\nb", ""), (0, 2));
        assert_eq!(counts("a", "a\n"), (1, 1));
        // Every pair of short texts.
        let texts: Vec<String> = (0..81)
            .map(|number: usize| {
                let lines = [1, 3, 9, 27].map(|part| ["", "a\n", "b\n"][number / part % 3]);
                lines.concat()
            })
            .collect();
        for old in &texts {
            for new in &texts {
                let (added, removed) = counts(old, new);
                assert_eq!(added + old.lines().count(), removed + new.lines().count());
            }
        }
    }

    #[test]
    fn two_far_changes_in_a_long_file_are_two_and_a_new_text_is_all_of_it() {
        let lines: Vec<_> = (0..20_000).map(|line| format!("line {line}\n")).collect();
        let old = lines.concat();
        let new = old.replacen("line 5\n", "five\n", 1);
        let new = new.replacen("line 19990\n", "", 1);
        assert_eq!(counts(&old, &new), (1, 2));
        let other = old.replace("line", "another");
        assert_eq!(counts(&old, &other), (20_000, 20_000));
    }

    #[test]
    fn a_patch_is_as_git_writes_it() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n";
        let new = "1\n2\n3\n4\nfive\n6\n7\n8\n9\n10\n11\n12\n13";
        assert_eq!(
            compare(Some(old), new).patch("a b.txt"),
            "diff --git a/a b.txt b/a b.txt\n--- a/a b.txt\n+++ b/a b.txt\n\
             @@ -2,7 +2,7 @@\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n\
             @@ -10,3 +10,4 @@\n 10\n 11\n 12\n+13\n\\ No newline at end of file\n"
        );
        assert_eq!(
            compare(None, "x\n").patch("n\n+++ b/other"),
            "diff --git a/n\u{fffd}+++ b/other b/n\u{fffd}+++ b/other\nnew file mode 100644\n\
             --- /dev/null\n+++ b/n\u{fffd}+++ b/other\n@@ -0,0 +1,1 @@\n+x\n"
        );
    }
}
