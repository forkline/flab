# Can Flab know what is at a place in the page of a server beside a conversation?

2 January 2027 · Chromium 161 and Firefox 162, Linux · For [pointing at the page](../decisions/0111-the-page-of-a-server-on-this-computer.md#you-point-at-a-part-of-it)

## Question

You press a place in the preview, and the agent should learn which one. The page has another origin, and the wall around it stays as it is. What can Flab learn from outside, what only with help from the page, and what can a page do with that?

## Setup

- The arrangement of [0111](../decisions/0111-the-page-of-a-server-on-this-computer.md): a page, a holder on the same port without a script, and in it a sandboxed page of another port. Plain servers of Node.js, without Flab.
- A transparent sheet of the outer page lies over the frame.
- The same page with a small script that answers what is at a place, over a `MessageChannel`. Once at its own size, and once at 0.47 of it, scrolled by 303 pixels.
- A page that answers a question with one text of 50 MB and 20,000 messages.

## Result

Both browsers did the same, unless it says otherwise.

| Tried from outside | What came |
| --- | --- |
| Move, press and turn the wheel over the sheet | The sheet got all of it, and the page nothing. It wasn't scrolled either. |
| The document, the address and how far it is scrolled | Nothing, or a `SecurityError` |
| `elementFromPoint` in the holder | The frame, and not what is in it |
| A picture with `drawImage`, `createImageBitmap` or `captureStream` | A `TypeError` |
| A picture with `getDisplayMedia` | Chromium opens its own dialog first. In this Firefox without a window: `NotFoundError`. |

| With a script in the page | What came |
| --- | --- |
| The element, its box, its text and how far the page is scrolled | Right, also at 0.47 |
| How long an answer takes | At most 1 ms |
| A message that is addressed to another origin | It didn't arrive |
| What the page learns | The place, and the address of Flab |
| The page that floods | All of it arrived, and the outer page stood still for up to 177 ms |

## What follows

- **The place, the size of the view and the address work with every page,** through a sheet of Flab's own.
- **The element needs a script in the page.** Flab offers to have the agent add it, and doesn't ask for it.
- **There is no picture.** A dialog of the browser at each press would be worse than none. You can still paste one.
- **Flab stops listening** to a page that says more than it was asked.

**Not tested:** Safari, because WebKit didn't start with this script here, a touchscreen, and pages that are in frames of their own.

## Repeat it

Three files and two servers are enough, as in [0111](../decisions/0111-the-page-of-a-server-on-this-computer.md#decision). What Flab does with it is tested in `ui/tests/core/point.spec.ts`.
