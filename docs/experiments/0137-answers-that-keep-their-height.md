# 137. Can the answers keep their height while one scrolls?

31 December 2026 · Chromium and WebKit from Playwright 1.66.1, on a Linux computer

## Question

The card of an approval says "Scroll to its end to allow it" while there is more to read. That line stood in the row of the answers, so the row was higher with it than without it, and the card was laid out anew each time that the line came or went ([0107](0107-the-line-that-kept-its-place.md)). Can the row keep its height, and does "Allow" then always go by the card as it is on the screen?

**Short answer:** yes. The line now lies over the text and takes no room. "Allow" counts once the end was in sight in the layout of now, and a change of the layout asks for it again.

## Setup

- 25 questions with commands of 2 to 6 lines and names of 0 to 40 words, each at many window sizes, 390 and 1024 px wide and 360 to 696 px high. In 16 of them the page opened at its size, and in 9 the window changed while the question was open.
- Each look waited until nothing moved, and noted whether "Allow once" counted and which text was in sight.
- [Page tests](../../ui/tests/core/allow.spec.ts) for a few of these sizes, a phone's keyboard that comes and goes, a question that grows, and the height of the row.

## Result

The runs with this card are still to come.

## What follows

- What tells somebody to scroll takes no room of its own. Then it can't change what it speaks about.
- The card remembers the layout in which the end was in sight: its width, its place, how long the text is, the room around it and the height of the answers. How far somebody scrolled is no part of it, so whoever goes back up to read once more doesn't have to go down again.
- A press looks at the card once more before it counts, also if the page hasn't drawn since the last change.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/allow.spec.ts --project=core --project=webkit`

**Not tested:** a phone itself, Flab's window and Firefox.
