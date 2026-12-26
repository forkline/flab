# 40. Is the real conversation tool smooth on a slow computer?

24 December 2026 · Chromium 161.0.8219.4 from Playwright 1.66.1, headless · For part 7 of [step 13](../plans/wave-4-the-working-day.md#7-the-tool-and-the-strip)

## Question

In [experiment 24](0024-a-long-conversation-in-its-frame.md), a prototype had up to 10% late frames with a CPU that is four times slower. 5% was the limit, and it stayed. Does `lab/conversation`, the tool that comes with Lab, stay below it?

## Setup

The same as there: 500 messages, a CPU that is four times slower by the browser's own setting, 12,000 pixels a second upwards for 2 seconds, and an answer that arrives. A frame is late after 25 ms. The tool and the prototype have the same messages and take turns, five rounds. The tool gets them as the core gives them. It runs on the same computer, a Ryzen 9 5950X, and other programs were working on it the whole time.

## Result

**Not reliably.** Late frames from the end of the conversation are usually below 5%. From the middle, where the messages were never on the screen before, they often aren't. The prototype in the same run isn't reliably below it there either.

Late frames of the tool, with the prototype in the same frame of the same run in brackets. Runs 1 to 4 are from the version with boxes of 20 and about right guesses of the height. In run 5, on the final code, other builds and tests were running, with a load of 14 to 17.

| Scrolling | Run 1 | Run 2 | Run 3 | Run 4 | Run 5 |
| --- | --- | --- | --- | --- | --- |
| No answer | 0.5% (1.2%) | 0.8% (1.3%) | 1.0% (10.2%) | 4.4% (8.7%) | 11.8% (19.6%) |
| An answer | 0.0% (0.7%) | 0.2% (0.2%) | 0.0% (1.7%) | 1.5% (4.0%) | 3.5% (10.6%) |
| Ten times as fast | 0.0% (1.9%) | 0.5% (0.5%) | 1.5% (4.7%) | 1.5% (20.3%) | 6.9% (25.6%) |
| From the middle, an answer | 2.9% (2.0%) | 6.3% (3.4%) | 11.9% (4.9%) | 9.0% (33.0%) | 24.5% (27.6%) |

The numbers follow the other work on the computer more than anything we changed last. We didn't get a run on a quiet computer. [Part 11](../plans/wave-4-the-working-day.md#11-measuring-the-real-one) measures again.

**The last messages are there after about 270 ms** in runs 1 to 4, and after 304 ms (258 to 635 ms) in run 5, with a limit of 800 ms.

### What made the difference

Our first version missed by far: 45% late frames from the middle, where the prototype had 10% in the same rounds. The time of the main thread in a usual frame shows why, measured while scrolling from the end:

| | Prototype | First version | Now |
| --- | --- | --- | --- |
| A frame, p50 | 10.6 to 13.6 ms | 17.7 ms | 6.7 to 8.7 ms |
| Of that, looking whether each message is near the visible part | 2.4 to 2.7 ms | 3.4 ms | 0.5 ms |

- **The browser looks at every message that it could skip, in each frame.** With boxes of 20 that it can skip as a whole, it looks at 25 boxes and the messages in two or three of them. Experiment 24 had boxes of 50, and only beyond the newest 500. This was most of the difference.
- **About right guesses of the height** for each kind of message, instead of one for all, brought "from the middle" from 6.0% to the numbers above.
- Smaller things that a trace showed: round corners on each message, `:has()` over all of them, a flex box for each tool call and each line of a diff, and asking for `scrollTop` after each new word.

## What went wrong on the way

- **We believed noise.** Without the prototype next to it, one version had 4% late frames, and 34% when we repeated it. A late frame also makes the next one late, because the page has moved twice as far. So the share of late frames jumps, and small changes can't be seen in it. The time of the main thread for each frame can be compared. Use it to find the reason, and the late frames only for the end.
- **Laying out a box early didn't help either.** An `IntersectionObserver` made a box visible 4,000 pixels before it was near, so that the box and its messages weren't laid out in the same frame. In one run with both and the prototype, late frames were 13.4, 11.9, 13.6 and 43.3% with it and 11.8, 3.5, 6.9 and 24.5% without, for the four kinds of scrolling above. It isn't in the tool.
- **Laying out the next messages while nothing else happens didn't help.** Plan and experiment 24 had expected that. With the boxes, it made no difference: 8.2 ms with it and 8.7 ms without, and the same slowest frames. It isn't in the tool.

## What follows

- The 5% limit is not met reliably, from the middle. Part 7 is built with that, and [part 11](../plans/wave-4-the-working-day.md#11-measuring-the-real-one) measures again.
- The tool stays an isolated one, and [0014](../decisions/0014-isolated-tools.md) stays as it is.
- Boxes of 20 for all messages, also for the newest ones. "Keep the text of all messages" turns skipping off for the newest 500, as before.
- Short diffs open by themselves, but only while nobody scrolls, and not where somebody reads.

## Not tested

- 5,000 messages, the way from a piece of the answer to the screen, keys and memory with the real tool. That is [part 11](../plans/wave-4-the-working-day.md#11-measuring-the-real-one).
- "Keep the text of all messages" with the slow CPU.
- A computer that really is slow, a phone, and a visible browser.

## Repeat it

The prototype is gone since [experiment 77](0077-the-real-conversation-tool-with-a-long-conversation.md). There: `node conversation.ts 500 --turns=5` in `ui/bench`, after `pnpm bench:conversation` in `ui/`. It compares with a page of plain text instead.
