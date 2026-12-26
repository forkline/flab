# 13. What protects a tool in Firefox?

23 December 2026 · Firefox 162.0.1 and Chromium 161 from Playwright 1.66.1, on Linux, against `lab serve`

## Question

Experiments [2](0002-frames-that-freeze.md) and [3](0003-frames-speed-and-network.md) only covered Chromium. Does a stuck tool freeze the rest in Firefox, and can a tool send data out?

## Setup

- The release build of `lab serve`, with the page and the tools inside, and the browser tests of `ui/`.
- **Network:** the ways out in `leaks.ts`, first from an ordinary page and then from a tool. Firefox's own log of name lookups shows which ones got through. WebRTC is aimed at a local UDP port, with Firefox set to allow that.
- **Stuck tools:** a page with two frames that send a message every 50 ms. One of them loops for five seconds. The longest silence of each shows who was frozen.

Playwright turns off part of Firefox's isolation (`fission.webContentIsolationStrategy` is 0), because it can't control frames in other processes. So we measured stuck tools with that setting at 0 and at 1, which isolates every site. The page did the measuring by itself.

## Result

**A stuck tool,** longest silence in milliseconds:

| | Page | Other tool |
| --- | --- | --- |
| Chromium, a host for each tool | 50 | 50 |
| Chromium, one host for both | 52 | **5,050** |
| Firefox that isolates sites, a host for each tool | 52 | 62 |
| Firefox that isolates sites, one host for both | 53 | **5,023** |
| Firefox as Playwright starts it, a host for each tool | **5,011** | **5,044** |

**The network,** from a tool:

| | Chromium 161 | Firefox 162 |
| --- | --- | --- |
| Requests, images, fonts, frames, workers | Blocked | Blocked |
| Preconnect, DNS prefetch, a download link | Blocked | **The host name got out** |
| WebRTC | Blocked | **Sent packets** |
| Submitting a form | Blocked | Unknown. It didn't show up from the ordinary page either. |

**The rest** works in Firefox: signing in with a link, reading events with `fetch`, refused requests, and keeping tools away from the page, its storage and each other.

## What follows

- A host for each tool also works in Firefox, as long as it isolates sites.
- Firefox doesn't have `Connection-Allowlist`, so a tool can send data out through host names and WebRTC. **Lab has to warn about that**, above all before it shows a tool from someone else.
- Browser tests about stuck tools say nothing about Firefox when Playwright drives it. All but one fail there, because the page freezes too.
- Vite listens only on `::1` here, and browsers use either address for `localhost`. That's one reason why `lab serve` takes both ([0027](../decisions/0027-signing-in-a-page.md)).

**Not tested:** a Firefox that Playwright didn't change, including which isolation setting it has by default. Safari, and Firefox on a phone.

## Repeat it

1. `pnpm exec playwright install firefox` in `ui/`.
2. `lab serve --tools ui/tests/tools --until-stdin-closes`, and a Playwright configuration with `browserName: 'firefox'` and its address.
3. For the network, start Firefox with `MOZ_LOG=nsHostResolver:5` and `MOZ_LOG_FILE`, use `leaks.ts` as `isolation.spec.ts` does, and search the log for the names. Set `network.http.speculative-parallel-limit` to 20 again, because Playwright sets it to 0. For WebRTC, set `media.peerconnection.ice.loopback`.
4. For stuck tools, set `fission.webContentIsolationStrategy` to 1, and let the page measure. The loop has to end by itself.
