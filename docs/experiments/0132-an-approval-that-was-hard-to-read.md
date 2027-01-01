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

A new test lets the real engines change a file, for five changes each: some words in the middle, a text at two places, a line that goes away, the last line, and a text with spaces at its end. It compares the change on the card with the file after the yes. It was the same in all ten cases.

Later, both engines changed files with other line ends and other places, 26 edits and 2 whole files of Claude Code and 3 edits of OpenCode, to see where a rule of the adapter could be wrong:

| What Claude Code does | What Flab shows |
| --- | --- |
| It takes the end of the line away too when it takes away what stands before it. With a text at several places, it does so only where a line ends there: `x y`, `y z` without `y` becomes `x y z`. | The same before the yes. **The finished step was wrong:** it showed an empty line that wasn't in the file. Both now use one rule. |
| It keeps the ends of all lines that it doesn't touch, also where they are mixed | A change within a line has the whole file, also with line ends of Windows |
| It writes new lines with the end that most lines of the file have | Only the two texts, without numbers. The same for a text that goes over several lines, or that goes away, in a file with `\r`. |
| It says what it did with `\n` for all ends | The finished step has `\n` too, on both sides |

OpenCode sends the file as it is, with all ends, before and after.

## What a time limit means

The card first said "It ends after 2 minutes" for `timeout`. That was wrong. With a limit of 2 s, a command that takes longer was moved to the background by both engines, and went on. So the card now says "The agent waits at most 2 minutes for it. It can go on after that." Both count in milliseconds: OpenCode called a limit of 2 "0.002 seconds". Another engine can count in seconds, so its number stands on the card as it came.

## A quarter of a pixel

At 1024 x 300 with the notice about the browser, the wheel in the card has to scroll the page too, until the answers are in view. With the name of the folder beside its value it no longer did, in Chromium and in each of 7 runs. The last 2.5 px of the buttons stayed below the window.

The text was 273.25 px high and its room 99 px. Chromium scrolls to whole pixels, so 0.25 px were left, and the wheel stayed with the card for them. With the folder below its name, the text was 297.5 px high, which it rounds up, and the wheel went on to the page. The lines of the card now have whole pixels: 20 instead of 20.25, and 19 instead of 18.75 for code.

## What was considered

- **Only the number, without the file:** ACP has a `line` for each location. It fits one place and not several, and it says nothing about the end of the file.
- **The page reads the file:** it would read it at another moment than the engine asked, and again each time that the card is drawn.
- **Put what Flab doesn't know behind a press:** a line that says "2 more things" is there, but nobody can tell from it whether they matter. So all of it is in sight.
- **A height in pixels:** what is little on a laptop is all of a phone. Half of the window leaves room for what was said before.

## Repeat it

`cargo test -p flab --test harnesses approval` with both engines installed, `cargo test -p flab --test claude changes`, and in `ui/`, after `pnpm build:tests`: `pnpm exec playwright test core/approval core/allow --project=core`.

Four of these edits are now in the test with both engines, which also compares the finished step with the file.

**Not tested:** Firefox, and an engine that ends a command at its limit.
