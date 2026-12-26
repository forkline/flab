# 72. Where does a press go right after a tool appears?

25 December 2026 · Chromium 161 from Playwright 1.66.1, full browser, without a window, drawing without a graphics card, on Linux · For [0014](../decisions/0014-isolated-tools.md)

## Question

Browser tests now and then pressed a button in a tool right after a change of workspace, and nothing happened. No event was in the tool, and the tool sent nothing. Is it a fault of Lab, can a person meet it, and how long does it last?

## Setup

The Runs workspace with sample data, hidden and shown again. Every frame and the page around it noted each pointer event before anything else could take it.

- **By coordinates:** a press at a fixed time after the frame was shown, eight times each.
- **With Playwright's `click`:** 20 times, as it is and with a tool that takes long to paint. For that, 12 pictures of noise were behind its content. They delay only the painting: the scripts and the layout of the tool don't wait for them.
- **What a person sees:** every picture that the browser put out, with its time, next to the time of the first pointer event in the tool. The pointer moved every few milliseconds.

## Result

The press goes to the `iframe` element in Lab's page, and the tool gets nothing. Some presses were split: the button went down on Lab’s page and up in the tool, which is no click either.

| Time after the frame was shown | Presses that arrived, of 8, in two rounds |
| --- | --- |
| 0 ms | 0 and 0 |
| 5 ms | 1 and 1 |
| 10 and 16 ms | 0 and 0 |
| 25 ms | 3 and 4 |
| 35 ms | 7 and 8 |
| 50 to 300 ms | 8 and 8 |

| Playwright's `click` | Lost |
| --- | --- |
| Tool that paints as always | 0 of 20 |
| Tool that takes long to paint | **20 of 20** |
| The same, and the test first moves the pointer until the tool hears of it | 0 of 20 |

| Six rounds each | First pointer event in the tool | First picture with the tool in it |
| --- | --- | --- |
| Tool that paints as always | 25 to 33 ms | 33 to 38 ms |
| Tool that takes long to paint | 72 to 95 ms | 67 to 96 ms |

So the browser sends a press to what it drew last. The layout is ahead of that, and Playwright asks the layout.

**A person who presses what they see can't lose a press this way.** The tool can be pressed in the moment in which it is seen, also when it is late. The one time in which the picture was 5 ms earlier is within the steps of the pointer.

## What follows

- Lab's page needs no change for this.
- Before each press into a tool, the tests move the pointer until the move arrives on that button (`ui/tests/pressing.ts`). A press itself is never sent again, so one that Lab loses fails a test.
- A move and a press also look anew for their button after 10 seconds, if nothing was pressed yet. A run that begins to wait goes from “Working” to “Waiting for you”, and its old row stays in the page, hidden. Playwright holds on to the row that it found, so a hover or a press that was on its way waited until the time was over (`ui/tests/pressing.spec.ts`). Not sooner: in a tab that isn't in front, each of them took 1 to 3 seconds, and one that was cut off after 2 seconds and begun again never got through.
- The tests that pressed again and again for this reason press once. That repeating also hid a real fault: right after typing in Lab's field, a press in a tool that shows another thing was refused without a word. See [0057](../decisions/0057-the-field-is-flabs.md).

## Repeat it

Log `pointerdown` in a capturing listener on every window with `page.addInitScript`. Put 12 SVG rectangles with an `feTurbulence` filter of 9 octaves behind the content of the tool. Hide its workspace for a second, show it, and call `click` with Playwright's own `test`.

Not tested: Firefox, Safari, a real screen and a graphics card, and a finger. Chromium can also drop presses to a frame from another origin that has just moved (`DiscardInputEventsToRecentlyMovedFrames`). It was off here. With that feature switched on by a flag for 500 ms, frames that moved still got every press, so whether and how it works in the Chrome that people have is open.
