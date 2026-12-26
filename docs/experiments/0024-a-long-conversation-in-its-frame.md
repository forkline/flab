# 24. Is a long conversation smooth in an isolated frame?

24 December 2026 · Chromium from Playwright 1.66.1 · For step 13 of the [plan](../plans/wave-4-the-working-day.md#step-13-conversation)

## Question

The conversation is the hardest case for isolated tools ([0014](../decisions/0014-isolated-tools.md)). Does a page with 500 messages, code and diffs open and scroll smoothly while a new answer arrives? If it doesn't, we rethink isolation for this tool.

## What "smooth" means

Written down before the first measurement. "Slow" is the same computer with the browser's own setting for a CPU that is four times slower.

| | 500 messages | 500, slow | 5,000 messages |
| --- | --- | --- | --- |
| From opening the tool to the last message on the screen | 200 ms | 800 ms | 300 ms |
| Frame time while scrolling, also while an answer arrives, p50 | 16.8 ms | 16.8 ms | 16.8 ms |
| The same, p99 | 25 ms | 50 ms | 25 ms |
| Frames that are late (over 25 ms) | 1% | 5% | 1% |
| From a piece of the answer at the shell to the screen, p50 | 35 ms | 50 ms | 35 ms |
| The same, p99 | 50 ms | 100 ms | 50 ms |
| From a key press to its letter while an answer arrives, p99 | 50 ms | 100 ms | 50 ms |
| Memory it adds, compared with the page before | 150 MB | | 500 MB |

All of these are upper limits, for an answer at the speed of a fast model. At ten times that speed, only the frame times and the key presses have to hold.

**Isolation passes** if the isolated tool stays inside the limits. If it doesn't, and the same page mounted directly does, isolation is the reason. If both fail, the page has to get better first.

## Setup

A small conversation tool in Lab's normal isolated frame, with data over the same bridge as every tool. The same code also runs directly in the page, for comparison. Headless Chromium 161 at 1360 × 820 on a Ryzen 9 5950X. Other programs were working on the same computer.

- **500 messages** are 100 questions, 100 answers (50 of them about 2,500 characters of Markdown with code), 250 folded tool calls, 50 of them with 400 lines, and 50 diffs, of which 10 have 400 changed lines. 5,000 messages are the same ten times.
- **The answer** comes in 250 pieces a second of 4 characters, and ten times as much. The tool draws once for each frame, however many pieces came.
- **Scrolling** is 12,000 pixels a second upwards for 2 seconds, from the end and from the middle, where nothing was on the screen before.

Ways to draw it, from simple to less simple:

| Way | |
| --- | --- |
| `plain` | Everything at once |
| `at once` | The browser may skip messages that aren't near the visible part (`content-visibility: auto`) |
| `end first` | Also shows the newest 50 first, and adds older ones for 6 ms in each frame |
| `skip all` | Also puts everything but the newest 500 into boxes of 50, which the browser skips as one |
| `in parts` | The same boxes, but the newest 500 are never skipped |

No virtual list was needed: all messages are in the page.

## Result

**Isolation passes on a normal computer, with 500 and with 5,000 messages. With the slow CPU, it missed one limit when we repeated the measurement:** too many late frames while scrolling quickly. The same page mounted directly stayed inside. See [the repetition](#the-repetition).

With `skip all`, isolated and direct:

| | 500 | 500, slow | 5,000 |
| --- | --- | --- | --- |
| Until the last message is there | 68 / 28 ms | 270 / 111 ms | 65 / 23 ms |
| Until all of them are there | 188 / 118 ms | 664 / 495 ms | 941 / 843 ms |
| Frame time p50, always | 16.7 ms | 16.7 ms | 16.7 ms |
| Frame time p99, the worst of four kinds of scrolling | 17 / 17 ms | 33 / 33 ms, from the second table | 17 / 17 ms |
| Late frames, all four together | 0 / 0 of 484 | See the second table | 0 / 0 of 484 |
| Piece to screen at the end, p50 | 13 / 11 ms | 24 / 16 ms | 13 / 12 ms |
| The same, p99 | 29 / 20 ms | 49 / 32 ms | 31 / 31 ms |
| Key to letter while an answer arrives, p99 | 15 / 16 ms | 24 / 21 ms | 18 / 18 ms |
| Memory it adds | 51 / 20 MB | | 162 / 120 MB |

At ten times the speed, keys and frames stayed inside the limits too. Pieces took up to 34 ms (p99), and 81 ms with the slow CPU.

**On a slow computer, one run says little,** because other work on the computer changes it. In a single run, 23% of the frames were late when scrolling from the middle, and the p99 was 67 ms. In others it was 0%. So we let four candidates take turns, five times. These are the late frames, with a limit of 5%:

| 500, slow | Isolated, `skip all` | Direct, `skip all` | Isolated, `in parts` | Direct, `in parts` |
| --- | --- | --- | --- | --- |
| No answer | 4.0% | 0.0% | 0.0% | 0.0% |
| An answer | 0.0% | 0.0% | 4.0% | 0.0% |
| Ten times as fast | 1.0% | 0.0% | **9.7%** | 0.0% |
| From the middle | 1.5% | 1.5% | **14.2%** | 0.7% |

In this comparison, `skip all` stays inside the limits, with a p99 of 33 ms at most. `in parts` doesn't. **A frame does cost something on a slow computer:** the same page mounted directly was never worse, and mostly better.

An earlier comparison, with data that had no long tool calls, gave the same picture, but 5.8% for `skip all` from the middle. So the margin is small.

### The repetition

The same five rounds, later on the same day and on the same computer, before the design was accepted. Late frames, with a limit of 5%:

| 500, slow | Isolated, `skip all` | Direct, `skip all` | Isolated, `in parts` | Direct, `in parts` |
| --- | --- | --- | --- | --- |
| No answer | 2.9% | 0.3% | 0.3% | 0.0% |
| An answer | 1.5% | 0.0% | 16.3% | 2.4% |
| Ten times as fast | **6.6%** | 0.5% | 30.9% | 3.8% |
| From the middle, an answer | **10.1%** | 3.1% | 47.5% | 8.9% |

The p99 of `skip all` was 50 ms from the middle, which is just the limit, and 33 ms otherwise. All four took turns, so they had the same other work next to them. By the rule that we wrote down first, **isolation is the reason** here.

What a person would see: on a computer that is four times slower, one frame in ten comes a frame or two late, while scrolling fast through messages that were never on the screen, and an answer arrives. Typing, opening and the answer itself stayed inside the limits, also with the slow CPU.

### What stays and what is lost

Isolated:

| | `plain` | `skip all` | `in parts` |
| --- | --- | --- | --- |
| Finding text, also in a folded tool call | Yes | Yes | Yes |
| Selecting across 470 messages | All | All | All |
| Messages for a screen reader | 500 of 500 | 500 of 500 | 500 of 500 |
| **Their text for a screen reader** | 200 of 200 | **Only what is visible** | 200 of 200. Of 5,000, the newest 500. |
| The text of an old message that gets the focus | Yes | Yes | Yes |

## What went wrong on the way

- **Skipped text isn't there for a screen reader.** [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/content-visibility) says that it is. In Chromium's accessibility tree the messages were there, but empty. Our own first check missed it, because it had searched and selected before, and that draws them.
- **`plain` fails with 5,000 messages.** More than half of the frames were late as soon as an answer arrived.
- **`end first` fails with 5,000 messages too,** isolated and direct: up to about 15% late frames. The browser looks at each message in each frame. Boxes solved it.
- **"Stay at the end" pulled the page back** when somebody scrolled up during a fast answer, because the scroll event comes a frame after the wheel. The wheel itself has to end it.
- **Our data was too easy at first.** By mistake, no tool call had a long output. All numbers here are from after that was corrected, except where it says otherwise.
- **Our first comparison wasn't fair.** The page that was mounted directly took fewer steps of the wheel and scrolled only half as far.

## What follows

- **The conversation stays an isolated tool like any other,** although it missed a limit. [0014](../decisions/0014-isolated-tools.md) stays as it is. The conversation shows what engines, files and web pages say, so it's the tool that needs the protection most. A few late frames on a slow computer cost less than that.
- **The limit stays too.** The tool of step 13 has to get below 5% with the slow CPU, for example by drawing the next messages before they are needed. If it can't, we decide again with those numbers.
- It draws as `skip all` does. What it needs from the library is in [0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new).
- **For screen readers** there is a switch, "Keep the text of all messages", as the first thing in the conversation that `Tab` reaches. It turns skipping off for the newest 500. Older messages get their text when they get the focus, so keys must lead from message to message.
- Don't build a virtual list. It would lose searching and selecting, and we don't need it.

## Not tested

- A real screen reader, a visible browser, Firefox and Safari, a phone, and a computer that really is slow.
- The browser's own `Ctrl+F`. We used `window.find`, which looks at the same text. In a frame without the keyboard it doesn't scroll to what it found, in none of the ways. Whether `Ctrl+F` opens a folded tool call has to be tried by hand.
- Text in large diffs. They are drawn when somebody opens them, so searching doesn't find them before.
- The way from the engine to the page. The pieces were made in the page. Step 13 measures the whole way in its last part.
- Pictures, and several conversations next to each other.

## Repeat it

The prototype is gone since [experiment 77](0077-the-real-conversation-tool-with-a-long-conversation.md), which measures the real tool. To repeat this one, check out a commit of 24 December 2026 and, in `ui/`, run `pnpm bench:conversation`, then in `ui/bench` `node conversation.ts` with `--large`, `--ways`, `--limits` or `--turns 5`.
