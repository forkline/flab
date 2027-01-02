# Is the change of 25 files as quick to open with lines that can be unfolded?

2 January 2027 · development build, Chromium, Linux · For [the change beside it](../decisions/0061-a-conversation.md#the-change-beside-it)

## Question

The change now names all lines of each changed file, opens with "All" and breaks long lines. Does 25 changed files, which come folded, open any slower than before?

## Setup

- A conversation with the fake engine that changed two lines in each of 25 files of 200 lines. A window of 1,440 × 900.
- The time begins when the press on "25 files changed" arrives in the page, and ends with the picture that has all 25 files.
- The tool and the program from before and after the change, one right after the other, three times each. Nine presses each time.

## Result

The middle one of nine, three times.

| | Before | After |
| --- | --- | --- |
| From the press to the 25 files | 147, 162 and 130 ms | 151, 130 and 136 ms |
| Rows of lines on the page | 0 | 0 |

## What follows

- It is no slower. The differences are within what one run differs from the next.
- **Nothing had to change for folded files:** their lines were drawn only when they are opened, before too. The lines of a whole file are read only when somebody presses on a gap, or when the last lines of an open file are drawn.

**Not tested:** Firefox, Safari, a phone, a slower computer, and files of several megabytes.

## Repeat it

Make 25 files of 200 numbered lines in a repository, let the fake engine change lines 50 and 150 of each, and time the press as in [experiment 164](0164-a-change-of-10000-lines.md).
