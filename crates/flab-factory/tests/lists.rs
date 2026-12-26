//! What happens to the entries of a list, and to their comments, when a file is changed.

use flab_factory::{Written, lost_comments, read_draft, write_yaml};
use serde_json::{Value, json};

/// Changes what a text says, and gives back the new text. Nothing may be lost unless said.
fn change(text: &str, change: impl FnOnce(&mut Value)) -> Written {
    let mut wanted = read_draft(text).unwrap();
    change(&mut wanted);
    let written = write_yaml(Some(text), &wanted).unwrap();
    assert_eq!(
        read_draft(&written.text).unwrap(),
        wanted,
        "{}",
        written.text
    );
    written
}

fn list<'a>(value: &'a mut Value, path: &str) -> &'a mut Vec<Value> {
    value.pointer_mut(path).unwrap().as_array_mut().unwrap()
}

fn take(value: &mut Value, path: &str, at: usize) -> Value {
    list(value, path).remove(at)
}

const BOARD: &str = "# A board.
title: Board
layout:
  columns:
    # The left one.
    - width: 1
      panels:
        - id: runs   # all of them
          tool: flab/run-list

        # What needs you.
        # Above the rest.
        - id: needs
          tool: flab/run-list
          inputs:
            product: { from: product }
          # still about needs
        # the end of the left list

    # The right one.
    - panels:
        - id: chat
          tool: flab/conversation
          # the end of chat

# After everything.
";

const LEFT: &str = "/layout/columns/0/panels";
const RIGHT: &str = "/layout/columns/1/panels";

#[test]
fn entries_move_with_their_comments() {
    let written = change(BOARD, |board| list(board, LEFT).swap(0, 1));
    let expected = "# A board.
title: Board
layout:
  columns:
    # The left one.
    - width: 1
      panels:
        # What needs you.
        # Above the rest.
        - id: needs
          tool: flab/run-list
          inputs:
            product: { from: product }
          # still about needs

        - id: runs   # all of them
          tool: flab/run-list
        # the end of the left list

    # The right one.
    - panels:
        - id: chat
          tool: flab/conversation
          # the end of chat

# After everything.
";
    assert_eq!(written.text, expected);
    assert!(written.lost.is_empty());

    let written = change(BOARD, |board| list(board, "/layout/columns").swap(0, 1));
    assert!(
        written
            .text
            .contains("  columns:\n    # The right one.\n    - panels:\n        - id: chat\n"),
        "{}",
        written.text
    );
    assert!(written.text.ends_with("left list\n\n# After everything.\n"));
    assert!(written.lost.is_empty(), "{:?}", written.lost);
}

#[test]
fn an_entry_goes_into_another_list_and_changes_there() {
    let written = change(BOARD, |board| {
        let mut needs = take(board, LEFT, 1);
        needs["title"] = json!("Needs you");
        list(board, RIGHT).insert(0, needs);
    });
    assert!(
        written.text.contains(
            "    - panels:
        # What needs you.
        # Above the rest.
        - id: needs
          tool: flab/run-list
          inputs:
            product: { from: product }
          title: Needs you
          # still about needs
        - id: chat
"
        ),
        "{}",
        written.text
    );
    assert!(written.lost.is_empty(), "{:?}", written.lost);
}

#[test]
fn a_new_entry_with_much_in_it_gets_lines_of_its_own() {
    let written = change(BOARD, |board| {
        list(board, RIGHT).push(json!({ "id": "a", "tool": "flab/a", "title": "A" }));
        list(board, "/layout/columns").push(json!({ "panels": [{ "id": "b", "tool": "flab/b" }] }));
    });
    assert!(
        written.text.contains(
            "          # the end of chat
        - id: a
          tool: flab/a
          title: A

    - panels: [{ id: b, tool: flab/b }]

# After everything.
"
        ),
        "{}",
        written.text
    );
}

#[test]
fn a_new_entry_that_is_brief_stays_on_one_line_as_its_neighbours_are() {
    let text = "columns:\n  - { title: New, where: { answered: no } }\n";
    let close = json!({ "title": "Close?", "where": { "last_at": { "older_than": "2w" } } });
    let written = change(text, |file| list(file, "/columns").push(close));
    assert_eq!(
        written.text,
        format!("{text}  - {{ title: Close?, where: {{ last_at: {{ older_than: 2w }} }} }}\n")
    );
    // Without room for it on a line, it gets one for each field.
    let title = "Close, because nobody has said a word about it for a long time";
    let long = json!({ "title": title, "where": { "answered": "no" } });
    let written = change(text, |file| list(file, "/columns").push(long));
    assert_eq!(
        written.text,
        format!("{text}  - title: {title}\n    where: {{ answered: no }}\n")
    );
}

#[test]
fn a_list_that_loses_everything_keeps_its_name() {
    let written = change(BOARD, |board| list(board, RIGHT).clear());
    assert!(
        written
            .text
            .contains("    - panels: []\n\n# After everything.\n"),
        "{}",
        written.text
    );
    assert_eq!(written.lost, ["# the end of chat"]);
    let again = change(&written.text, |board| {
        let runs = take(board, LEFT, 0);
        list(board, RIGHT).push(runs);
    });
    assert!(again.lost.is_empty(), "{:?}", again.lost);
    assert!(again.text.contains("- id: runs   # all of them\n"));
}

#[test]
fn a_comment_apart_from_both_stays_where_it_is() {
    let text = "a:\n- one # 1\n\n# apart\n\n- two\n# last\nb: c\n";
    let written = change(text, |file| list(file, "/a").swap(0, 1));
    assert_eq!(
        written.text,
        "a:\n- two\n\n# apart\n\n- one # 1\n# last\nb: c\n"
    );
    let written = change(text, |file| {
        list(file, "/a").remove(1);
        list(file, "/a").push(json!("three"));
    });
    assert_eq!(
        written.text,
        "a:\n- one # 1\n\n# apart\n\n- three\n# last\nb: c\n"
    );
    let written = change(text, |file| {
        list(file, "/a").pop();
    });
    assert_eq!(written.text, "a:\n- one # 1\n\n# apart\n\n# last\nb: c\n");
}

#[test]
fn what_is_inside_of_an_entry_stays_as_written() {
    let text = "a:
  - id: x
    note: |
      # no comment
      second

    other: &here \"y\"
  - id: y
    list: [a,   b]  # flow
    more:
    - - deep
      - er
";
    let written = change(text, |file| list(file, "/a").swap(0, 1));
    let expected = "a:
  - id: y
    list: [a,   b]  # flow
    more:
    - - deep
      - er
  - id: x
    note: |
      # no comment
      second

    other: &here \"y\"
";
    assert_eq!(written.text, expected);
}

#[test]
fn entries_without_an_id_of_their_own() {
    let text = "a:\n- id: x # first\n  n: 1\n- id: x # second\n  n: 2\n- plain # third\n";
    let written = change(text, |file| {
        list(file, "/a").rotate_left(1);
        list(file, "/a")[0]["n"] = json!("3");
    });
    assert_eq!(
        written.text,
        "a:\n- id: x # second\n  n: 3\n- plain # third\n- id: x # first\n  n: 1\n"
    );
}

#[test]
fn a_field_in_front_of_the_dash_comes_and_goes() {
    let text = "a:\n  -   width: 1 # w\n      panels:\n        - p\n";
    let written = change(text, |file| {
        file["a"][0].as_object_mut().unwrap().remove("width");
    });
    assert_eq!(written.text, "a:\n  -   panels:\n        - p\n");
    assert_eq!(written.lost, ["# w"]);
    let written = change(text, |file| {
        file["a"][0] = json!({ "note": "n", "width": "1", "panels": ["p"] });
    });
    assert_eq!(
        written.text,
        "a:\n  -   note: n\n      width: 1 # w\n      panels:\n        - p\n"
    );
    assert!(written.lost.is_empty());
}

#[test]
fn line_ends_and_the_last_line_stay_as_they_are() {
    for ending in ["\n", "\r\n"] {
        let text = ["a:", "- one #\tfirst", "- two"].join(ending);
        let written = change(&text, |file| list(file, "/a").swap(0, 1));
        assert_eq!(written.text, ["a:", "- two", "- one #\tfirst"].join(ending));
    }
}

#[test]
fn lists_inside_of_panels() {
    let text = "columns:
- panels:
  - id: a # a
    tool: x
  - tabs: # the tabs
    # first tab
    - id: b
      tool: x
    - id: c # c
      tool: x
  - columns:
      # narrow
      - width: 1
        panels:
        - id: d # d
          tool: x
      - width: 2 # wide
        panels:
        - id: e
          tool: x
- panels:
  - id: f
    tool: x
";
    let written = change(text, |file| {
        list(file, "/columns/0/panels/1/tabs").swap(0, 1);
        list(file, "/columns/0/panels/2/columns").swap(0, 1);
        let d = take(file, "/columns/0/panels/2/columns/1/panels", 0);
        list(file, "/columns/1/panels").push(d);
        let a = take(file, "/columns/0/panels", 0);
        list(file, "/columns/0/panels/0/tabs").push(a);
    });
    let expected = "columns:
- panels:
  - tabs: # the tabs
    - id: c # c
      tool: x
    # first tab
    - id: b
      tool: x
    - id: a # a
      tool: x
  - columns:
      - width: 2 # wide
        panels:
        - id: e
          tool: x
      # narrow
      - width: 1
        panels: []
- panels:
  - id: f
    tool: x
  - id: d # d
    tool: x
";
    assert_eq!(written.text, expected);
    assert!(written.lost.is_empty(), "{:?}", written.lost);
}

/// Numbers that look random, the same ones every time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }

    fn one_in(&mut self, most: usize) -> bool {
        self.below(most) == 0
    }
}

/// A panel as it is written, with the comments that are its own.
struct Panel {
    id: String,
    lines: String,
    comments: Vec<String>,
}

struct Column {
    comments: Vec<String>,
    /// Comments between its panels that belong to none of them.
    apart: Vec<String>,
    panels: Vec<Panel>,
}

#[derive(Default)]
struct Board {
    comments: usize,
    panels: usize,
}

impl Board {
    fn comment(&mut self, dice: &mut Dice, owner: &mut Vec<String>) -> String {
        self.comments += 1;
        let space = [" ", "\t", ""][dice.below(3)];
        let comment = format!("#{space}c{};", self.comments);
        owner.push(comment.clone());
        comment
    }

    /// With the dash at the start, and the fields two further.
    fn panel(&mut self, dice: &mut Dice) -> Panel {
        self.panels += 1;
        let id = format!("p{}", self.panels);
        let mut comments = Vec::new();
        let mut lines = String::new();
        for _ in 0..dice.below(3) {
            lines += &format!("{}\n", self.comment(dice, &mut comments));
        }
        lines += &format!("- id: {id}");
        if dice.one_in(3) {
            lines += &format!("  {}", self.comment(dice, &mut comments));
        }
        lines += &format!("\n  tool: flab/{id}\n");
        match dice.below(6) {
            0 => lines += "  note: |\n    # text\n\n    more\n",
            1 => {
                let comment = self.comment(dice, &mut comments);
                lines += &format!("  inputs:\n    {comment}\n    a: {{ from: product }}\n");
            }
            2 => {
                let comment = self.comment(dice, &mut comments);
                lines +=
                    &format!("  tabs:\n  - id: {id}a  {comment}\n    tool: x\n  - id: {id}b\n");
            }
            3 => lines += "  inputs: { a: { from: none } }\n",
            _ => {}
        }
        if dice.one_in(5) {
            lines += &format!("    {}\n", self.comment(dice, &mut comments));
        }
        Panel {
            id,
            lines,
            comments,
        }
    }
}

fn indented(lines: &str, by: usize) -> String {
    let spaces = " ".repeat(by);
    let lines = lines.split_inclusive('\n').map(|line| {
        if line == "\n" {
            line.to_owned()
        } else {
            format!("{spaces}{line}")
        }
    });
    lines.collect()
}

/// Changes a board in many ways at once, and says what went wrong.
fn one_board(dice: &mut Dice) -> Result<(), String> {
    let mut board = Board::default();
    let mut columns: Vec<Column> = (0..1 + dice.below(4))
        .map(|_| {
            let mut comments = Vec::new();
            for _ in 0..dice.below(2) {
                board.comment(dice, &mut comments);
            }
            let panels = (0..1 + dice.below(4)).map(|_| board.panel(dice)).collect();
            Column {
                comments,
                apart: Vec::new(),
                panels,
            }
        })
        .collect();

    // Where the lists stand is the same in one file, and differs from file to file.
    let out = 2 * dice.below(2);
    let inner = 2 * dice.below(2);
    let spaced = dice.one_in(2);
    let mut text = "title: A # t\nlayout:\n  columns:\n".to_owned();
    for (at, column) in columns.iter_mut().enumerate() {
        if at > 0 && spaced {
            text += "\n";
        }
        let head: String = column
            .comments
            .iter()
            .map(|one| format!("{one}\n"))
            .collect();
        text += &indented(&head, 2 + out);
        text += &indented("- panels:\n", 2 + out);
        for (at, panel) in column.panels.iter().enumerate() {
            if at > 0 && dice.one_in(4) {
                let comment = board.comment(dice, &mut column.apart);
                text += &format!("\n{comment}\n\n");
            } else if at > 0 && spaced {
                text += "\n";
            }
            text += &indented(&panel.lines, 4 + out + inner);
        }
    }
    text += "# the end\nflows: true\n";
    let windows = dice.one_in(3);
    if windows {
        text = text.replace('\n', "\r\n");
    }
    if dice.one_in(4) {
        text.truncate(text.trim_end().len());
    }

    let mut wanted = read_draft(&text).map_err(|problems| format!("{problems:?}\n{text}"))?;
    let same = write_yaml(Some(&text), &wanted).map(|written| written.text);
    if same.as_ref() != Some(&text) {
        return Err(format!("changed without a reason\n{text}\n{same:?}"));
    }
    let mut gone: Vec<String> = Vec::new();
    let mut changed: Vec<String> = Vec::new();

    // Remove columns, and then panels, moves and new ones in the others.
    let mut kept: Vec<(Option<&Column>, Vec<Value>)> = Vec::new();
    for (column, value) in columns.iter().zip(list(&mut wanted, "/layout/columns")) {
        if dice.one_in(8) {
            gone.extend(column.comments.iter().cloned());
            gone.extend(column.panels.iter().flat_map(|one| one.comments.clone()));
            // Those that no panel owns go with their list.
            gone.extend(column.apart.iter().cloned());
        } else {
            let panels = value["panels"].as_array().unwrap().clone();
            kept.push((Some(column), panels));
        }
    }
    for (column, panels) in &mut kept {
        let column = column.unwrap();
        for at in (0..panels.len()).rev() {
            let id = panels[at]["id"].as_str().unwrap().to_owned();
            let panel = column.panels.iter().find(|one| one.id == id).unwrap();
            // One stays, by which the column is known.
            if id != column.panels[0].id && dice.one_in(6) {
                gone.extend(panel.comments.iter().cloned());
                panels.remove(at);
            } else if dice.one_in(6) {
                let field = ["title", "tool"][dice.below(2)];
                panels[at][field] = json!("New");
                changed.push(id);
            }
        }
        for at in (1..panels.len()).rev() {
            if dice.one_in(2) {
                panels.swap(at, dice.below(at + 1));
            }
        }
    }
    // A panel goes to a column that keeps more of its own than it gets from any one.
    if kept.len() > 1 {
        let (from, to) = (dice.below(kept.len()), dice.below(kept.len()));
        let own = |at: usize, kept: &[(Option<&Column>, Vec<Value>)]| kept[at].1.len();
        if from != to && own(from, &kept) > 2 && own(to, &kept) > 1 {
            let first = &kept[from].0.unwrap().panels[0].id;
            let at = kept[from]
                .1
                .iter()
                .position(|one| one["id"] != json!(first));
            let panel = kept[from].1.remove(at.unwrap());
            let at = dice.below(kept[to].1.len() + 1);
            kept[to].1.insert(at, panel);
        }
    }
    for number in 0..dice.below(3) {
        let new = json!({ "id": format!("n{number}"), "tool": "flab/new", "title": "A" });
        match dice.below(3) {
            0 => kept.push((None, vec![new])),
            _ if !kept.is_empty() => {
                let to = dice.below(kept.len());
                let at = dice.below(kept[to].1.len() + 1);
                kept[to].1.insert(at, new);
            }
            _ => {}
        }
    }
    for at in (1..kept.len()).rev() {
        if dice.one_in(2) {
            kept.swap(at, dice.below(at + 1));
        }
    }
    let new_columns = kept
        .into_iter()
        .map(|(_, panels)| json!({ "panels": panels }));
    wanted["layout"]["columns"] = new_columns.collect();

    let fail = |what: &str, result: &str| {
        Err(format!(
            "{what}\n--- before\n{text}\n--- wanted\n{wanted:#}\n--- result\n{result}"
        ))
    };
    let Some(written) = write_yaml(Some(&text), &wanted) else {
        return fail("can't be written", "");
    };
    let result = &written.text;
    if read_draft(result).ok().as_ref() != Some(&wanted) {
        return fail("says something else", result);
    }
    let all = lost_comments(&text, "");
    let now = lost_comments(result, "");
    for comment in &all {
        let count = now.iter().filter(|one| *one == comment).count();
        let may_go = gone.iter().any(|one| one == comment);
        if count > 1 || (count == 0 && !may_go) {
            return fail(&format!("{comment:?} is there {count} times"), result);
        }
    }
    if lost_comments(&text, result) != written.lost {
        return fail("other comments are lost than it says", result);
    }
    let plain = result.replace("\r\n", "\n") + "\n";
    let untouched = columns
        .iter()
        .flat_map(|column| &column.panels)
        .filter(|panel| !changed.contains(&panel.id))
        .filter(|panel| wanted.to_string().contains(&format!("\"{}\"", panel.id)));
    for panel in untouched {
        if !plain.contains(&indented(&panel.lines, 4 + out + inner)) {
            return fail(&format!("{} isn't as it was", panel.id), result);
        }
    }
    if windows && result.replace("\r\n", "").contains('\n') {
        return fail("a line ends differently", result);
    }
    Ok(())
}

#[test]
fn many_changes_at_once_lose_and_double_nothing() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for number in 0..1500 {
        if let Err(what) = one_board(&mut dice) {
            panic!("board {number}: {what}");
        }
    }
}
