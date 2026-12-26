# 3. Are isolated frames fast enough, and do they really have no network?

23 December 2026 · Chromium 161, headless, Ryzen 9 5950X · Led to [0014](../decisions/0014-isolated-tools.md)

## Question

Can every tool, including our own diff viewer, run isolated and still feel fast? And does the isolation really stop a tool from sending data out?

## Speed

The same run viewer, in an isolated frame and mounted directly. Ranges are the medians of three runs of the benchmark.

| | Isolated | Direct |
| --- | --- | --- |
| Open the viewer | 47 to 60 ms | 11 to 12 ms |
| Show a 50,000-line diff | 30 to 37 ms | 23 to 29 ms |
| Frame time while scrolling it (p50 / p99) | 16.7 / 16.8 ms, none late | 16.7 / 16.8 ms, none late |
| Read a small record | 0.1 ms | under 0.1 ms |
| Memory added by 8 viewers, small diff | 145 to 146 MB | 18 MB |
| Memory added by 8 viewers, 50,000-line diff | 283 to 285 MB | 98 to 101 MB |

If the eight frames shared one host, and so one process, they would add about 62 MB, but a stuck one would freeze the rest.

## Network

A test tool tries every way we know to send something out, and the browser's own network log shows what left.

| | Result |
| --- | --- |
| Requests, images, fonts, frames, forms, workers | Blocked by the content security policy |
| DNS prefetch, preconnect and connections opened ahead of a blocked page | **Leaked host names.** The policy doesn't cover them. |
| WebRTC | **Sent packets.** The policy doesn't cover it. |
| All of these with an added `Connection-Allowlist` header | Blocked |

Test browsers can hide this. With Playwright's default flags, preconnect and DNS prefetch did nothing. With a normal profile they went out. The tests therefore start Chromium with a normal profile.

[Connection-Allowlist](https://github.com/WICG/connection-allowlists) shipped in [Chrome 152](https://developer.chrome.com/blog/connection-allowlist-announcement.md).

## What follows

- "Our tools get no shortcuts" can stay.
- The cost is memory. Unloading tools that aren't visible is the first thing to try if it matters.
- In a browser without `Connection-Allowlist`, a tool could send data out through host names or WebRTC. Lab has to warn about that.

**Not tested:** the conversation, which is the hardest case, other browsers and slower computers.

## Repeat it

In `ui/`: `pnpm bench` (about 30 seconds) and `pnpm test`. See `isolation.spec.ts` and `leaks.ts`.
