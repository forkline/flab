# 157. Why did a preview have no height, and why was the end of a long diff out of view?

1 January 2027 · WebKit 2413 and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

Two tests failed in WebKit on GitHub: “nothing moves for who writes when a preview comes” in [previews.spec.ts](../../ui/tests/core/previews.spec.ts) and “a diff of 50,000 lines” in [runs.spec.ts](../../ui/tests/core/runs.spec.ts). Does something move for a person there, or are the tests at fault?

**Short answer:** the tests were at fault in both. The first measured a panel in the moment in which another one took its place. The second pressed a key right after the keyboard came into the diff, so soon that WebKit didn't bring the diff into view any more. No hand is that fast.

## Setup

- The logs of about 140 failed jobs with page tests. Each of the two tests failed in one of them. The page as it was when the diff failed says which lines were drawn.
- Both tests with a log for each frame: the height of the card and of the panel in it, how far the page and the diff were scrolled, and when the keyboard and the key came.
- WebKit's source at [`a8901c8`](https://github.com/WebKit/WebKit/tree/a8901c88de7e2d400792a8bc6e8b12d24b612844), read on 31 December 2026. It is newer than the WebKit of the tests.

## Result

### The preview

The first height was missing, and the later one was 186. Before a preview is there, a panel with the same name stands in its place. When the preview comes, it replaces that panel.

- **Neither the panel nor the field moved.** In all 6 runs, 5 of them in WebKit, the panel was 186 pixels high from the first frame to the last, in both states, and never missing in a frame. The field stood still. The card gets 48 pixels higher when its buttons come, and it grows upwards.
- **Playwright found the first panel, and it was gone before it was measured.** Asked for the height again and again while the preview came, it said “no height” once in 2,762 times in WebKit, and 186 pixels all other times.

### The diff

The last line was in the page and out of view for 20 seconds. The lines that were drawn say that the diff was scrolled to its end, or at most six lines short of it. So the page around it wasn't scrolled: without that, the diff begins below the edge of the tool.

- WebKit scrolls to what got the keyboard with a timer of its own, a moment later. When a key scrolls something before that, it gives the timer up (`scheduleScrollToFocusedElement` and `cancelScheduledScrolls` in `LocalFrameView.cpp`).
- The test gave the diff the keyboard and pressed `End` 1 to 2 ms later.

The page was kept busy for 300 ms right after the diff got the keyboard, and `End` was pressed in that time:

| | Last line in view |
| --- | --- |
| WebKit, `End` at once | 0 of 8 |
| WebKit, `End` once the diff is in view | 8 of 8 |
| Chromium, `End` at once | 2 of 2 |

In the 8, the page stayed at its top and the diff went to its end, as on GitHub.

**Seen on the way:** when a question comes above the diff, WebKit moves the diff 326 pixels down, and its end goes out of view. Chromium scrolls along and moves it by 56. A person would see that too. That releases of WebKitGTK before 2.54 don't scroll along was known ([experiment 86](0086-what-the-oldest-webkitgtk-lacks.md)). Nothing was changed about it.

## What follows

- The test of the preview lets the page itself write down each height of the panel, in every frame. It checks more than before: a panel that is higher or missing for one frame fails it. With a first panel made 20 pixels higher, it saw both heights in 10 of 10 runs.
- The test of the diff waits until the diff is in view, and then presses `End`. It would also fail if the keyboard came into the diff and the page didn't show it.
- With that, both passed 12 of 12 times in WebKit and 4 of 4 in Chromium. That alone proves little, since they passed nearly always before.

## Repeat it

In `ui/`: `FLAB_WEBKIT=1 pnpm exec playwright test tests/core/runs.spec.ts tests/core/previews.spec.ts --project=webkit -g "50,000 lines|who writes when a preview comes" --repeat-each=12`. To see the diff fail, call `focus()` on it in the tool's page, keep that page busy for 300 ms in the same call, and press `End` 100 ms after its start.

**Not tested:** Safari and Flab's own window, and `Tab` with `End` right after it by a real hand.
