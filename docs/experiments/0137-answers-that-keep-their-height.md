# 137. Can the answers keep their height while one scrolls?

31 December 2026 · Chromium and WebKit from Playwright 1.66.1, on a Linux computer

## Question

The card of an approval says "Scroll to its end to allow it" while there is more to read. That line stood in the row of the answers, so the row was higher with it than without it, and the card was laid out anew each time that the line came or went ([0107](0107-the-line-that-kept-its-place.md)). Can the row keep its height, and does "Allow" then always go by the card as it is on the screen?

**Short answer:** not known yet, because the runs with this card are still to come. The line now lies over the text and takes no room. "Allow" is meant to count once all of the text went through sight in the layout of now, and a change of the layout begins at its start again.

## Setup

- 25 questions with commands of 2 to 6 lines and names of 0 to 40 words, each at many window sizes, 390 and 1024 px wide and 360 to 696 px high. In 16 of them the page opened at its size, and in 9 the window changed while the question was open.
- Each look waited until nothing moved, and noted whether "Allow once" counted and which text was in sight.
- [Page tests](../../ui/tests/core/allow.spec.ts) for a few of these sizes, a phone's keyboard that comes and goes, a question that grows, larger letters, zooming in, `Tab` past the text, low windows, a press that is held while the card changes, and the height of the row. Four more go through 26 heights, each with something else at its end: a sentence of the engine, a command, fields and a change of a file.

## Result

The runs with this card are still to come.

## What follows

- What tells somebody to scroll takes no room of its own. Then it can't change what it speaks about.
- One rule is enough: the card notes how far down the text has been in sight without a gap, from its start on. A change of a size or of the text begins at the start again. Sizes are the width of the card, how long its text is, the height of the answers and the room in which it is seen. How far somebody scrolled, in the card or on the page, is no part of it, so whoever goes back up to read once more doesn't have to go down again.
- The rule beside "Allow … here" is read in the same way.
- A press looks at the card once more before it counts, also if the page hasn't drawn since the last change. The card has to be the same as when the finger or the key went down.
- Text that changes is shown from its start again. The page reads the conversation anew each time that the engine says something, and the same text then changes nothing.
- `Tab` can go from the title straight to the answers. The text in between doesn't count as read then, and the card asks for it. Other ways to jump, such as `End`, stay as they were.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/allow.spec.ts --project=core --project=webkit`

**Not tested:** a phone itself, Flab's window and Firefox.
