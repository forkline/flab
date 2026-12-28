# 85. Can the app keep a tool from taking all the memory?

27 December 2026 · `flab` and `flab-app` 0.1.0-rc.2 as release builds, WebKitGTK 2.54.5 (GTK 3), Linux 6.18, X11 without a graphics card · For [0108](../decisions/0108-the-desktop-app.md) and [0014](../decisions/0014-isolated-tools.md)

## Question

[Experiment 84](0084-what-the-tests-found-in-webkit.md#a-tool-in-a-loop-can-take-all-the-memory) found that a tool can take all the memory of the computer with messages in a loop. Can WebKit's own limit stop that, or does the app have to? What else grows?

**Short answer:** WebKit's limit can't, because the thread that would look at it is the one that the tool keeps busy. The app looks from outside, ten times a second, and ends the page at 2 GB. A tool can also fill the app itself, and WebKit's network process, so those have limits too.

## Setup

- A tool in Flab's real page that does one thing a fixed number of times and then stops, in the namespace of [experiment 81](0081-can-flab-be-a-desktop-app-with-tauri.md#repeat-it) and under a limit of 4 GB for all of it. **Never without an end, and never without such a limit.**
- Every 0.1 seconds, from `/proc`, what a process has for itself: `RssAnon`, `RssShmem` and `VmSwap`.
- For low limits a build with the feature `automation`, which no release has. The real limit once, in the release build, with messages of 3 GB at most.
- The source of WebKitGTK 2.42 to 2.54.5.
- A conversation of 5,000 messages, as in [experiment 77](0077-the-real-conversation-tool-with-a-long-conversation.md), with 20 more edits of 16,000 lines each. The tool calls `requestIdleCallback`, which WebKit doesn't have, so for this we replaced that call.

## Result

### What grows

In MB, before and at the most, without the limits:

| The tool did | Process of the page | Network process | The app |
| --- | --- | --- | --- |
| 300,000 messages to the page, in one go | 155 → 482 | 24 | 70 |
| 2,000 messages of 200 kB | 146 → 931 | 23 | 64 |
| 1 GB of arrays | 159 → 1,225 | 24 | 70 |
| 30,000 images from its own address | 155 → 355 | **24 → 1,041** | 80 |
| 400 blobs of 1 MB | 137 → 442 | **14 → 398** | 54 |
| 100,000 changes of its own address (`location.hash`) | 159 → 319 | 26 | **69 → 593** |
| 5,000 entries for "back", 20,000 errors, 2,000 windows, 500 frames | up to 176 | 25 | 70 |

WebKit tells the app about each change of an address, faster than the app can take note of it.

### Why WebKit's own limit isn't enough

WebKitGTK has `WebKitMemoryPressureSettings`. In a page's process a timer of the main thread compares the size with the limit, every 30 seconds unless told otherwise. A tool runs on that thread. As long as it loops, the timer doesn't fire. We read that in the source and didn't try it.

The network process has the same timer, and a tool can't keep its thread busy. There the limit works: with one of 200 MB, WebKit ended the process at 451 and 410 MB and started another, and the page went on. The images and blobs that weren't done were lost. The proxy that keeps tools offline is set for the new one too.

### With the limits

| | Before | After |
| --- | --- | --- |
| Messages in a loop, limit 400 MB | Grows until they stop | Ended at 390 to 451 MB, and the bar was there |
| The same with the release build and its 2 GB | 3.5 GB in 8 seconds, in experiment 84 | Ended at 2,051 MB, and the second time at 2,036 |
| Changes of the address, limit 200 MB for the app | 593 MB | Page ended, with the app at 245 MB |
| A second window beside it | | Went on, with the same process |
| Closing the window while a tool floods | The window was gone at once, and the process went on: from 0.7 to 1.9 GB, until the messages stopped | The window and the process were gone together, 1.8 seconds later, when the loop had ended |

"Start this window again" brought Flab back at the same place, signed in. The same tool did it once more, and the bar then offered the recovery screen first, which opened.

**WebKit doesn't say which process belongs to a window,** and it takes another one for some pages: the recovery screen asks for that with `Cross-Origin-Opener-Policy`. At first the app took that for a fault and didn't open the recovery screen beside a second window. Now it looks for new processes each time a page comes up. If it still had the wrong window, the memory would go on, and then the app ends the pages of the others too.

**Closing** let a page go without ending its process. WebKit gives a page ten seconds to notice that nobody is there, which is enough for 5 GB. At first we asked the page whether it still answers, and that wasn't enough: it did, right after its loop, and then grew to 3.6 GB with the messages that waited. So the window now goes to an empty page first, which takes the tools and their messages with it, and after 3 seconds in any case the app ends the process. Until then the limit holds.

### Memory of a graphics card

A tool in the window got WebGL 2 and 20 textures of 64 MB. Without a graphics card they are in the page's process and were counted. On a card they are the driver's. Linux can say how much that is, in the `drm-` lines of `/proc/<pid>/fdinfo`, if the driver tells.

With 4 textures of 64 MB on an NVIDIA card, in a program without a window:

| | Before | After |
| --- | --- | --- |
| `drm-` lines, in 3 open files of the card and 18 of NVIDIA's | None | None |
| `RssAnon` | 15 MB | 271 MB |

So NVIDIA's driver 620.85 tells nothing. The process grew all the same, because the driver kept a copy of textures that were never drawn. We don't rely on that. Intel's and AMD's drivers tell it, by the kernel's documentation, but we had none to try.

### How much a page needs

| | Process of the page |
| --- | --- |
| Flab, just opened | 150 to 220 MB |
| The conversation with 5,000 messages and 20 large edits, 37 MB of record | 547 MB |
| One of the large edits opened, and all of it scrolled up and down | 712 MB at the most |

## What follows

- **2 GB for the page of each window,** and a quarter of the memory on a computer with less than 8 GB, but never below 1 GB. That is almost three times the longest conversation that we have, and still above it on a small computer.
- **1 GB for the app and for the network process each.** They need 80 and 30 MB.
- The app ends the page through WebKit, never with a signal.
- Without `requestIdleCallback`, each conversation with a change showed an error in the window, and its short changes didn't open by themselves. Fixed in [experiment 86](0086-what-the-oldest-webkitgtk-lacks.md).
- **No WebGL in the window,** because we couldn't show that it is counted. The app adds what a driver tells, each connection once. That is tested with lines written after the kernel's documentation, not with a card.
- The app can't tell which tool it was. It says "a tool", and the recovery screen has the list.

**Not tested:** WebKit's own limit during a loop; other ways to fill the app; many windows that each stay below their limit, which can still fill a small computer; a canvas and layers on a graphics card, and a chip that shares the computer's memory; a page that needs more than 2 GB for something useful.

## Repeat it

`just test` has the flood of the page, with a limit of 200 MB, and closing a window that is at work. For the rest, a tool with one of the loops above and an end, in a namespace, under `systemd-run --user --scope -p MemoryMax=4G -p MemorySwapMax=0`. `FLAB_APP_MEMORY_MB`, `FLAB_APP_OWN_MB` and `FLAB_APP_NETWORK_MB` set the limits of a build with `--features automation`.
