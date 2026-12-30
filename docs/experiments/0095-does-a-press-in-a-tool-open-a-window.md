# 95. Does a press in a tool open a window of the page?

29 December 2026 · WebKitGTK 2.54, on Linux · For [0014](../decisions/0014-isolated-tools.md#a-link-opens-with-the-press)

## Question

A link in a tool took two presses: one in the tool, and one in a dialog of Flab's. The dialog was there also because WebKit opens a window only in what follows from a press, and the press is in the frame of the tool. Can the page open it with the first press?

**Short answer:** yes, but not from the message port that tools talk through. A message to the window carries the press along, for a bit less than a second, also into timers.

## Setup

- A window with WebKitGTK's web view, on an X server of its own. It counted what the web view asked for, as Flab's own window does, and opened nothing.
- A page with a frame of another origin and `sandbox="allow-scripts"`, with a button and a message port to the page. `xdotool` moved the pointer and pressed, so the press was a real one.
- Chromium and WebKit from Playwright open every window that a page asks for, also without a press. So they say nothing here.

## Result

| The press comes to the page | Decided after | Did the page open a window? |
| --- | --- | --- |
| Through the port | At once | **No** |
| Through the window | At once, or after 1 or 5 requests to a server | Yes |
| Through the window | 100, 300 and 800 ms in one timer | Yes |
| Through the window | 1,500 and 3,000 ms in one timer | No |
| Through the window, and the address through the port | 150, 400 and 700 ms later, with timers at 0, 50, 150, 300, 600 and 900 ms | Yes |
| The same | 1,100 ms later | No |

- **`navigator.userActivation.isActive` was true each time,** also when nothing opened. So the page can't ask whether it may.
- **`window.open` gives back nothing** with `noopener`, and always in Flab's own window. So the page doesn't hear that nothing opened.

## What follows

- Right before a tool asks for an address, its library sends one word without any content to the window of the page. It can do nothing more than let the page use the press.
- The page sets a few timers when that word comes, and the first one after the decision opens the address.
- If the word is missing or came too long ago, Flab shows the address with a button, as before.

Not tested: Safari on a Mac, and an older WebKitGTK.

## Repeat it

One page and one frame as above, a web view that counts `create` with `is_user_gesture`, and `xdotool click 1` below `xvfb-run`.
