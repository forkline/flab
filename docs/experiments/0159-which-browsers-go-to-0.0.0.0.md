# 159. Which browsers go to `http://0.0.0.0`?

1 January 2027 · Chromium 161 and WebKit 27.2 as Playwright has them, headless, Linux · For [the links in what a command printed](../decisions/0014-isolated-tools.md#an-address-in-what-a-command-printed)

## Question

Many servers print `http://0.0.0.0:port` when they start. A press on it opens that address. Does it then reach the server?

**Short answer:** in Chromium yes, in WebKit no. WebKit asks the server for nothing.

## Setup

- A small HTTP server in Node on `0.0.0.0` with a free port.
- Each browser opens that port at `127.0.0.1`, at `0.0.0.0` and at `localhost`, each in a new page and with a limit of 15 seconds. The server writes down the host that each request names.
- In Chromium, also a press on a link to `0.0.0.0` in a conversation on Flab's page. There the small server listened on `127.0.0.1`.

## Result

| Address | Chromium | WebKit |
| --- | --- | --- |
| `127.0.0.1` | Answered | Answered |
| `localhost` | Answered | Answered |
| `0.0.0.0` | Answered | No answer within 15 s, and the server was never asked |

The press in Chromium reached its server too.

## What follows

- The link still opens what is printed. In a browser that doesn't go there, the person types `localhost` instead.

Not tried: Firefox, Safari itself, other systems, and a browser on another computer, for which `0.0.0.0` is never the server's computer.

## Repeat it

Start `python3 -m http.server --bind 0.0.0.0 8000` and go to `http://0.0.0.0:8000/` in the browser.
