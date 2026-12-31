# 132. Why was an approval hard to read, and sometimes wrong?

31 December 2026 · Claude Code 2.1.358 and OpenCode 2.6.6 with a scripted model, on a Linux computer

## Question

In [the walk through T3 Code and Flab](0151-a-walk-through-t3-code-and-flab.md), a question for a change of one line named the file three times, with its whole path. It had words such as `replace_all`, said that the change was in line 1, and that there was no line break at the end. The change was in the middle of the file, and the file had one. Where does each of these come from, and can Flab know better?

**Short answer:** the wrong number and the wrong end came from Flab's adapter for Claude Code. It sent the two texts of the `Edit` as if they were the whole file. The rest came from the page, which showed whatever it had no words for.

## What was wrong, and where

| What a person saw | Where it came from | Now |
| --- | --- | --- |
| The path three times | The adapter's title, the page's own line "File", and the name above the change. A long title was cut, so the page didn't know it as the path. | The adapter cuts no path in a title. The page leaves out what it says already. |
| The whole path of a file in the folder | The page had nothing to compare it with, and can't see a link | The runner looks once and writes down where each file is |
| `replace_all`, `cwd` | `cwd` is from the adapter, so that a person knows the folder. `replace_all` is Claude Code's. The page showed both as they were. | The runner says in words what a setting means, and which fields are said by that |
| Line 1 | The adapter: only the part was there | The adapter sends the whole file before and after, or says that it is a part |
| "No line break at the end" for a file that has one | The same. The part had none. | The same |
| Everything between the first and the last difference as one change | The page compared only the beginning and the end of both texts | It draws each place with its number, with the comparison that tools use |

OpenCode sends the whole file before and after by itself, so its numbers were right. The recovery screen had the same two faults as the page, and has the same repair.

**A record from before** can't be repaired: the file isn't in it. The page and the recovery screen see that the change is the text that the tool was given, and show it without numbers.

## Does the file then say what was shown?

A new test lets the real engines change a file, for five changes each: some words in the middle, a text at two places, a line that goes away, the last line, and a text with spaces at its end. It compares the change on the card with the file after the yes. It was the same in all ten cases. When Claude Code takes the text of a line away, it takes the end of the line too, and the adapter knows that.

## What was considered

- **Only the number, without the file:** ACP has a `line` for each location. It fits one place and not several, and it says nothing about the end of the file.
- **The page reads the file:** it would read it at another moment than the engine asked, and again each time that the card is drawn.
- **Hide what Flab doesn't know:** then somebody could allow what they never saw. It is one press away, and the card says how many there are. A field that could be another file or another text stays in sight.
- **A height in pixels:** what is little on a laptop is all of a phone. Half of the window leaves room for what was said before.

## Repeat it

`cargo test -p flab --test harnesses approval` with both engines installed, `cargo test -p flab --test claude changes`, and in `ui/`, after `pnpm build:tests`: `pnpm exec playwright test tests/core/approval.spec.ts --project=core`.

**Not tested:** a file with line ends of Windows in the real Claude Code. In such a file, Flab shows a part if the new text has several lines or is empty. Firefox.
