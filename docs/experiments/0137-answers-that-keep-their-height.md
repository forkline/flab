# 137. Can the answers keep their height while one scrolls?

31 December 2026 and 1 January 2027 · Chromium and WebKit from Playwright 1.66.1, on a Linux computer

## Question

The card of an approval says "Scroll to its end to allow it" while there is more to read. That line stood in the row of the answers, so the row was higher with it than without it, and the card was laid out anew each time that the line came or went ([0107](0107-the-line-that-kept-its-place.md)). Can the row keep its height, and does "Allow" then always go by the card as it is on the screen?

**Short answer:** yes. The line now lies over the text and takes no room, and the row was as high with it as without it in the window where that was compared (390 × 640). In no look did "Allow" count while text was still below what was in view. It counts once somebody has gone through all of the text in the layout of now, and a change of the layout begins at its start again.

## Setup

- 25 questions with commands of 2 to 6 lines and names of 0 to 40 words, each at many window sizes, 390 and 1024 px wide and 360 to 696 px high. In 16 of them the page opened at its size, and in 9 the window changed while the question was open.
- Nothing was scrolled before a look. Each waited until nothing moved, and noted whether "Allow once" counted and whether any text was still below what was in view. Text above it wasn't measured.
- [Page tests](../../ui/tests/core/allow.spec.ts) for a few of these sizes, a phone's keyboard that comes and goes, a question that grows, larger letters, zooming in, `Tab` past the text, low windows, a press that is held while the card changes, and the height of the row. Four more go through 26 heights, each with something else at its end: a sentence of the engine, a command, fields and a change of a file.
- A script that answers with the wheel, the keys and a finger, in windows of 360 × 160, 360 × 240, 360 × 300, 390 × 360 and 640 × 200 px. It took a short command, a long sentence of the engine and a web page with a very long address, each with and without the notice about the browser above the conversation.

## Result

The card was the same in all runs. Between some of them the rest of the page changed with `main`.

- **The 25 questions, in Chromium:** 1,486 looks. "Allow once" counted in 615 of them, and in none of these was any text still below what was in view.
- **Six other kinds of question, in Chromium:** 186 looks at 31 sizes, with a long sentence, more fields, new files and a tool with its fields. "Allow once" counted in 79, again with no text still below.
- **Getting to a yes, in Chromium:** in all 90 cases of the script. In 3 of them, with the keys at 360 × 160 below the notice, its first run pressed the keys in a fixed order and didn't get there. A second run did what the line of the card said, and got there after 9 to 17 more presses.
- **Where the button was at the end:** the script of the six other kinds also went for a yes, with the wheel and the keys at 13 sizes. In 141 of 156 tries, "Allow once" counted at the end and the whole button was in view. In the other 15, at 390 × 160 and 390 × 200, it counted too, but the button was partly or wholly out of view: 12 times with the wheel, which this script turns only down, and 3 times with the keys, where the button had the focus. Nobody pressed it or scrolled back up there. The script with the 90 cases also scrolls up, and got to a yes at 360 × 160 and 640 × 200.
- **The page tests:** 40 of 40 passed in Chromium. In WebKit 39 passed, and the one that zooms with two fingers doesn't run there. The 83 [tests of the conversation](../../ui/tests/core/talk.spec.ts) passed in both.

One more comparison, with an earlier draft of this card, is missing. Its script had a fault and stopped twice before its first test.

## What follows

- What tells somebody to scroll takes no room of its own. Then it can't change what it speaks about.
- One rule is enough: the card notes how far down somebody has gone through the text without a gap, from its start on. What they scroll past counts as read. A change of a size or of the text begins at the start again. Sizes are the width of the card, how long its text is, the height of the answers and the room in which it is seen. How far somebody scrolled, in the card or on the page, is no part of it, so whoever goes back up to read once more doesn't have to go down again.
- The rule beside "Allow … here" is read in the same way.
- A press looks at the card once more before it counts, also if the page hasn't drawn since the last change. The card has to be the same as when the finger or the key went down.
- Text that changes is shown from its start again. The page reads the conversation anew each time that the engine says something, and the same text then changes nothing.
- `Tab` can go from the title straight to the answers. The text in between doesn't count as read then, and the card asks for it. What the card can't know is among the limits in [0055](../decisions/0055-where-a-conversation-works.md#what-you-see-before-you-answer).

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/allow.spec.ts --project=core --project=webkit`

**Not tested:** a phone itself, Flab's window and Firefox.
