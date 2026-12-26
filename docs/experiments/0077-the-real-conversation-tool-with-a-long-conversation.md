# 77. Is the real conversation tool smooth with a long conversation?

25 and 26 December 2026 · Chromium 161.0.8219.4 from Playwright 1.66.1, headless · Node 26.15, Linux 6.18 · For part 11 of [step 13](../plans/wave-4-the-working-day.md#11-measuring-the-real-one)

## Question

[Experiment 24](0024-a-long-conversation-in-its-frame.md) measured a prototype, and [experiment 40](0040-the-conversation-tool-on-a-slow-computer.md) only late frames of the real tool. Does `lab/conversation`, with all that it has today, stay inside the limits of experiment 24? Those are written for 500 messages and for 5,000. Here, the column for 500 also counts for 100 and 1,000.

## Setup

- The built page and tool, `lab` built for release, and an engine of the measurement that follows a script. A piece goes from the engine through the runner, the record and the core into the tool. No model is involved.
- **The conversations** are written into the files of a conversation by the program, the same ones every time. Of ten messages, two are questions, four are tool calls (one in ten with 400 lines of output), one is a change with a diff (one in five of them with 400 changed lines), one is short, and one is an answer of about 2,500 characters with code. Some answers have a chart, some a block that asks Lab (`query` in place of `rows`), and some messages are other agents. 5,000 messages are 73,000 elements in the page and a record of 22 MB.
- The same method as in experiment 24: 500 or so pieces of 4 characters in two seconds, and ten times as much. Scrolling at 12,000 pixels a second for 2 seconds. A frame is late after 25 ms. "Slow" is a CPU that is four times slower by the browser's own setting.
- A Ryzen 9 5950X with 32 threads that other programs used too. The load beside a number is that of the last minute.

## Result

**On a normal computer it is smooth, with 100 to 5,000 messages.** Only the way of a piece to the screen misses its limit with 5,000, by a little. **With the slow CPU, late frames while scrolling from the middle aren't reliably below 5%** with 1,000 messages, and are far above it with 5,000, for which no limit was written down.

The middle of three runs or more, and the worst in brackets:

| | Limit, 500 | 100 | 500 | 1,000 | Limit, 5,000 | 5,000 |
| --- | --- | --- | --- | --- | --- | --- |
| Opening to the last message | 200 ms | 94 (108) | 97 (137) | 103 (137) | 300 ms | 111 (140) |
| Until all are there | | 119 | 245 | 441 | | 1,741 |
| The same from a press in the list, last / all | | 27 / 63 | 31 / 196 | 35 / 385 | | 30 / 1,636 |
| Frame time p50 | 16.8 ms | 16.7 | 16.7 | 16.7 | 16.8 ms | 16.7 |
| Frame time p99 | 25 ms | 16.8 | 16.8 | 16.8 | 25 ms | 16.8 (33) |
| Late frames | 1% | 0% | 0% | 0% | 1% | 0% (1.7%) |
| Piece to screen p50, ms | 35 | 20 to 27 | 22 to 26 | 25 to 31 | 35 | **32 to 40 (47)** |
| Piece to screen p99, ms | 50 | 38 to 42 | 40 to 43 | 37 to 43 (73) | 50 | **50 to 64 (88)** |
| Key to letter p99, while an answer arrives | 50 ms | 18 | 17 | 18 | 50 ms | 18 |
| Memory it adds | 150 MB | 18 MB | 28 MB | 52 MB | 500 MB | 112 MB |
| Memory after an hour of news | 150 MB | | 146 MB | | 500 MB | 224 MB |

With the slow CPU. The limits are those of 500 messages:

| | Limit | 100 | 500 | 1,000 | 5,000 |
| --- | --- | --- | --- | --- | --- |
| Opening to the last message | 800 ms | 340 (423) | 316 (330) | 299 (454) | 347 (537) |
| Until all are there | | 426 ms | 994 ms | 1.5 s | 7.1 s |
| Frame time p99 | 50 ms | 33 | 33 | 50 | 67 to 117 |
| Piece to screen p50 | 50 ms | 24 to 32 | 29 to 37 | 31 to 41 (51) | 60 to 100 |
| Piece to screen p99 | 100 ms | 42 to 46 (51) | 45 to 61 | 54 to 69 (177) | 75 to 188 |
| Key to letter p99 | 100 ms | 21 | 21 | 25 | 21 |

Ten times as fast isn't counted for the pieces, as in experiment 24. Keys and frames stayed inside their limits then too.

**Late frames with the slow CPU,** five rounds each, or three with 5,000. A page of 2,000 lines of plain text that was scrolled in the same rounds had none, so the machine alone doesn't make them, but it makes a slow frame of Lab a late one.

| Scrolling | 500, load 9 to 10 | 500, load 17 | 1,000, load 9 to 10 | 1,000, load 9 to 14 | 5,000, load 12 |
| --- | --- | --- | --- | --- | --- |
| No answer | 1.1% | 2.6% | 0.6% | 4.3% | **19%** |
| An answer | 0.3% | 0.3% | 0.0% | 0.2% | 0.8% |
| Ten times as fast | 0.3% | 0.7% | 0.0% | 2.4% | 0.3% |
| From the middle, an answer | 0.3% | 2.4% | 4.7% | **13.5%** (a middle round 7.2%, the worst 55%) | **51%** |

Another five rounds of 1,000 at load 16 had 9.0% from the middle, with a middle round of 4.4%.

**Saying something** (with an engine that has to start), the middle of five:

| | 100 | 1,000 | 5,000 |
| --- | --- | --- | --- |
| Until Lab has it, pressed in the page | 83 to 94 ms | 104 to 122 ms | 209 to 296 ms |
| Until it is among the messages | 270 to 280 ms | 268 to 396 ms | 660 to 936 ms |
| With `lab talk` | 55 to 65 ms | 80 to 123 ms | 270 to 299 ms |

That confirms [experiment 31](0031-following-a-conversation.md): Lab reads the whole record to see what is allowed right now. The first page of the 5,000, when the index is made, took 0.45 to 0.6 s.

**What stays and what is lost** is as with the prototype: the browser's search finds the first message and text in a folded tool call, and a selection across all messages is whole. A screen reader has the text of what is visible, and with "Keep the text of all messages" that of the newest 500.

## What costs the time with 5,000 messages

A trace of the tool's process while scrolling with the slow CPU shows the recalculation of styles: 12 to 16 ms in a frame in which only about 60 elements get a new style, and 3 ms with 1,000 messages. It grows with the size of the page. With all but 1,000 of the older messages taken out by hand, late frames fell from 60% to 11%. Taking away the `:has()` rules, the containers of the blocks or the hovering made no difference.

Without `content-visibility` on each message, so only on the boxes of 20, 5,000 messages had 11% late frames from the middle instead of 52%. With 500 and 1,000 it was no better and in places worse, so the tool isn't changed.

The pieces arrive later with 5,000 for the same reason, as far as we can tell: with 100 messages the same way took 20 to 27 ms. That wasn't traced.

## What follows

- The tool stays as it is, and so does [0014](../decisions/0014-isolated-tools.md).
- **What would help a very long one** is fewer elements in the page: for example the older boxes as one element each with their plain text, drawn when they come near. The browser's search and a selection still have to find everything. That is a larger change, and nothing of it is built. Cheaper, and to try first: `content-visibility` only on the boxes once a conversation is longer than about 2,000 messages.
- The limit for the pieces was written for the way from the page to the screen. Here they come from the engine, so with 5,000 messages the small miss isn't all the tool's.
- Saying something in a very long conversation still takes a quarter of a second, and more until it shows. Nothing was done about it.
- The prototype is gone. `ui/bench` measures the tool that comes with Lab.

## What went wrong on the way

- **A late frame depends on the load** far more than on anything else here, as in experiment 40. A number is only worth something beside the load and another run.
- A time written into an answer to find it again was taken in by Markdown, and never showed. In the hour of news it is a message of its own.

## Not tested

- A real model, a real screen reader, a visible browser, Firefox, Safari, a phone, and a computer that really is slow.
- A day of using it, which the plan asks for too.
- The hour of news was written into the record in half a minute, not in an hour, and not through the engine.
- A run with a quiet machine: the load was never below 5.

## Repeat it

In `ui/`, `pnpm bench:conversation` builds the page and `lab` and measures 100 messages, in half a minute. After that, in `ui/bench`, `node conversation.ts <messages>` with `--slow`, `--say`, `--hour`, `--limits` or `--turns=5`, as its first lines say. Each takes about a minute.
