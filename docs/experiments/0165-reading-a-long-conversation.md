# 165. Is a long conversation still smooth with folded steps and coloured code?

2 January 2027 · Chromium 161.0.8219.4 from Playwright, headless, Linux, `flab` as a debug build · For [reading what it did](../decisions/0061-a-conversation.md#reading-what-it-did)

## Question

The steps of a finished turn fold into one line, and code in an answer has colours. Is opening and scrolling a conversation of 200 turns still smooth, also with a block of code of 2,000 lines in its last answer? How much does the tool grow?

**Short answer:** Yes. The last message is there 49 ms after the press and all colours after 65 ms, and no frame is late. With a CPU that is 4 times slower it is 126 and 216 ms, with 1 late frame of 609. The tool grows by 15 kB, 5.7 kB compressed.

## Setup

- The conversation of [experiment 77](0077-the-real-conversation-tool-with-a-long-conversation.md) with 1,000 messages: 200 turns, each with two or four steps, answers with code and large changes.
- One more answer at its end with 2,000 lines of TypeScript. Every line has something with a colour but the closing and the empty ones.
- Opened three times from the list. Scrolled five times for a second with the wheel, 12 px in a millisecond, once beside the code and once on it. A frame is late if it takes more than 25 ms.
- The load of the computer was 5 to 7, from other work.

## Result

The middle of three, with the fastest and the slowest:

| From the press in the list | Normal CPU | 4 times slower |
| --- | --- | --- |
| To the last message | 49 ms (48 to 77) | 126 ms (118 to 276) |
| To all colours of the 2,000 lines | 65 ms (52 to 89) | 216 ms (164 to 418) |
| To all 200 turns | 457 ms (451 to 506) | 1.5 s (1.5 to 1.9) |
| **Late frames:** the conversation | 0 of 305 | 1 of 304, 33 ms |
| The code | 0 of 305 | 0 of 305 |

Without the long block, the same 200 turns are there after 39 ms and all of them after 435 ms. While an answer arrives, no frame was late while scrolling, a piece of it was on the screen after 25 ms (36 ms for 99 of 100), and a key made its letter in 16 ms or less for 99 of 100.

An earlier run with a load of 17 to 21 had 1 late frame of 609, and 13 of 599 with the slower CPU, the longest 83 ms.

**The tool's files:**

| | Before | Now |
| --- | --- | --- |
| Script | 226,588 bytes (77.3 kB compressed) | 241,701 bytes (83.0 kB) |
| Style | 13,719 bytes | 15,768 bytes (3.8 kB) |

That is all of it: folding, the answered question and the colours. Nothing is loaded later.

## What follows

- The parts of 50 lines and 5 ms at once are enough. There is no need for a worker.
- A short block of code isn't left out by the browser while it is out of view. The browser's guess of its height is wrong by each line that is broken, and in one picture the end of an answer was a line too low. That is the likely reason: no test made it happen again.

## Not tested

- Firefox and WebKit, a real phone, and a browser window that somebody sees.
- The same measurement with the version before, side by side. Experiment 77 has older numbers, from a release build.
- An answer with many long blocks, and lines of many thousand characters.

## Repeat it

In `ui/`, `pnpm build:tests`. Then in `ui/bench`, `node conversation.ts 1000 --code=2000`, with `--slow` for the slower CPU. Each takes 20 s.
