# 98. Why did four more page tests fail now and then?

30 December 2026 · Chromium 161 and WebKit 2413 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0057](../decisions/0057-the-field-is-flabs.md)

## Question

Two runs of the checks on main and one of a merge request that only changes documents failed, in four tests that had passed before. Are the tests at fault or Flab, as in [91](0091-page-tests-that-fail-now-and-then.md) and [93](0093-page-tests-in-webkit-on-githubs-runners.md)?

**Short answer:** behind two of them were faults of Flab, and one of those lost what somebody was typing. A fifth test failed for a fault too: Flab [didn't count a press](#a-press-that-the-browser-says-later) that the browser had not told it of yet.

## Setup

- The page snapshots of the failed jobs.
- On one computer: each test many times over, on one to three processors with four tests at once.
- On the runners: the test of the click into the tool, with every pointer event, every move of the keyboard and every size of the tool's frame written down, in the page and in the tool.

## Result

| Test | Cause | At fault |
| --- | --- | --- |
| The example of requests, set up and filled (WebKit) | The test pressed "Add" and wrote into the field. When Flab's answer with the card arrived, the page put the keyboard back on "Add", and the words went nowhere. | **Flab** |
| Flab goes away and comes back | See [below](#an-error-because-flab-stops). | **Flab** |
| A click into the tool right after an answer | See [below](#a-press-while-the-tool-gets-its-room-back). | Test |
| Nothing is sent until the engine and the model are known | It pressed a row in the tool and filled the field at once. Flab shows what a tool asks for only while the keyboard is in that tool, and it was in the field by then. 2 of 12 tries on two processors, and none of 50 since the test waits for the conversation. | Test |

While looking at the first: the same happened after an answer to a question when another question was open. The keyboard went to the next question, also from the field in the middle of a word. Both are repaired. After an answer, the keyboard only moves on if it is still in the card that was answered, or nowhere. After "Add", it only goes back there if it is nowhere.

### An error because Flab stops

- The snapshot showed "Flab can't read your products yet. Task 332 was cancelled." in the place of the run.
- When `flab serve` stops, it cuts off the reads that haven't begun. The connections live for a moment longer, so one of them answered with that error.
- The page took it for an answer about the products. Without products and a list of runs, it shows how to set Flab up. That stays until Flab is back.
- Now an answer with a status of 500 or above is held back once Flab stops, so the connection closes and the page keeps what it shows, but a look at a folder for Setup that is cut off (`in_time` in `ready.rs`) is still answered as if nothing was found.
- The moment didn't come on purpose: 0 of about 32,000 connections that asked for products while Flab stopped. The test of the repair ends the server while a request is on its way.

### A press while the tool gets its room back

- While a question is open, the tool in that test is 21 pixels high. When the question goes, it is 392.
- The test moved the pointer until a move arrived in the tool, and then pressed. In 6 of 510 tries on the runners in Chromium, the press went to Flab's page and not to the tool: the tool had changed its height in between, and the browser sends a press to what it [drew last](0072-presses-before-a-tool-is-drawn.md). None of 102 on the computer did.
- No key got into the field in any of them. The keyboard was in the frame, with nothing clicked in it.
- The test now waits until the question has gone. It checks the same as before.

In a second round, the sizes of the frame were written down too:

| Test | Presses that went to Flab's page |
| --- | --- |
| As it was | 1 of 220 |
| It waits until the question has gone | 0 of 220 |

| Time in the one that failed | What happened |
| --- | --- |
| 0 ms | The move that the test waited for arrives in the tool |
| 32 ms | The question has gone, and the frame is 392 pixels high instead of 21 |
| 43 ms | The press goes to Flab's page |
| 49 ms | The tool hears of its new size |

With the wait, the click came at most 0.8 seconds after Flab had put the keyboard into the field. Flab takes it out of a tool for about 4.6 seconds after that, so the test still presses in that time.

### A press that the browser says later

A fifth test failed in two full runs on a busy computer and passed in 39 repeats alone: "what a preview would do is a line in its panel" in `previews.spec.ts`. It then failed on GitHub too, in Chromium. After "Leave it", the next `Enter` in the preview brought no line with "Answer it".

- After "Leave it", a preview gets its next line only for a press. Flab asks the browser whether there was one (`navigator.userActivation`) when the tool's request arrives.
- In Chromium, a tool runs in a process of its own. Its request comes to the page directly, and the word about the press by way of the browser's main process. Nothing says which one is first.
- Flab waited for the keyboard, which comes by another way too, but not for the press. If the request was first, the press was none: no line in a preview, a refusal with a wrong reason in a tool that you have, and a link that didn't open.

A page with a tool in a frame, without Flab. The tool sends a message for each event, and the keyboard was in it already, with the last press more than 5 seconds ago:

| Browser | Event | The message was first | The press came at most |
| --- | --- | --- | --- |
| Chromium | A key goes down | 40 of 48 | 1.2 ms later |
| Chromium | The pointer goes down | 48 of 48 | 1.2 ms later |
| Chromium | A click | 4 of 48 | 1.2 ms later |
| Chromium, all on one processor, with a page that is busy for 40 of 45 ms | A key goes down | 16 of 16 | 63 ms later |
| WebKit, a page that is busy or not | Any of the three | 0 of 288 | |

- Most requests come later than the event, because the tool does something first. So it was rare, and a busy computer made it likelier.
- Flab now waits up to 150 ms for the press, and then looks again at where the keyboard is. What comes in that time doesn't count if the keyboard left the tool or somebody pressed something on Flab's own page. A press in another tool moved the keyboard at most 4 ms after it counted (60 tries in Chromium, 40 in WebKit), and Flab gives that 100 ms.
- The test presses `Enter` with the keyboard in the preview and more than 5 seconds after the last press, as in the first row. Both orders of the message and the press were not noted in a run that failed, so this is what fits and not what was seen.
- In WebKit, the page and the tool share a process, and the message was never first. So a refusal there has another cause.

## What follows

- What the page does with the keyboard after it waited for something looks first at where the keyboard is now.
- What a tool asks for with a press waits for the browser to say that there was one.
- A test that presses in a tool waits for what changes the height of that tool.
- A test that fills the field after a press in a tool waits for what the press does.

## Repeat it

`pnpm exec playwright test --repeat-each=50` with the name of the test, on runners of the same kind. For the press: write down `pointerdown` in a capturing listener in the page and in the tool. For the last part: note `navigator.userActivation.isActive` when a message of the tool arrives, and then every millisecond. Playwright's `evaluate` counts as a press, so nothing may call it before.

**Not tested:** Firefox. The tests ran in WebKit only on the runners.
