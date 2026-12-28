# 92. Can Flab's page tell a press in a frame from one beside it?

28 December 2026 · Chromium, Firefox and WebKit from Playwright 1.66.1, without a window, on a Linux computer · For [0015](../decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything)

## Question

A preview opens by itself, and may only get somewhere in Flab right after the person pressed something in it. What does the page around a frame of another origin know about that? And can the frame take the keyboard from somebody who writes beside it?

## Setup

A page with a button, a field and a frame of another origin with `sandbox="allow-scripts"`. The frame calls `focus()` every 300 ms as long as it doesn't have the keyboard. A script moves the pointer and presses, and reads `document.activeElement`, `navigator.userActivation` and the events of the page.

The first tries called `focus()` through Playwright. Whatever it calls in a page or a frame counts as a press there, in all three browsers, so the frame has to do it by itself.

## Result

| | Chromium | WebKit | Firefox |
| --- | --- | --- | --- |
| The frame takes the keyboard before anybody pressed anything | No | No | **Yes** |
| The same right after a press beside it | No | No | **Yes** |
| The same in the seconds after a press in it | Yes | Yes | Yes |
| `inert` on the frame stops that | No | No | No |
| `userActivation.isActive` of the page after a press in the frame | Yes, for about 5 s | Yes | Yes |
| The same after a press beside it | Yes | Yes | Yes |
| `pointerover` on the frame when the pointer goes in | Yes | Yes | Yes |
| `activeElement` during `blur` of the window | The frame | The frame | **`body`,** and the frame one task later |

- **Nothing says where somebody pressed.** That the frame has the keyboard and that something was pressed is true together also when a frame in Firefox takes the keyboard after a press beside it, and when Flab brings it there itself.
- **A pointer that only rests goes "into" a frame too,** when what covered the frame is gone or the page was scrolled. The event then has the place where the pointer was before. Moving on inside of the frame gives the page no event.
- **What was typed after that went into the frame,** in all three.
- **What a frame can't bring about** is that the pointer moves into it, and outside of Firefox that it gets the keyboard without a press in it.

## What follows

- A press in a preview counts if the last one on Flab's own page is more than 6 seconds ago (one more than counts, because Flab and the browser may count from another moment), or if the pointer moved into the frame after it, or the keyboard did where the browser guards it (`isPressedIn` in `preview-keyboard.ts`). A press on a line of Flab's doesn't let the preview get anywhere.
- A pointer that only rests doesn't count. So in Firefox, who presses something on Flab's page, scrolls to a preview and presses in it within 6 seconds gets the line, but the page doesn't scroll to it, and the preview goes nowhere. The next press after that counts.
- As long as a preview is open, Flab gives a field the keyboard back, and looks again one task after `blur`. What guards the field of a conversation against tools that you kept looks only at `blur`, so in Firefox it doesn't catch them. That is open.

Not tested: Safari, a touch screen, and a window of WebKitGTK.
