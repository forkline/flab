# 162. Where does the first letter go that somebody types after a press in a tool?

1 January 2027 · Chromium 1260 and WebKit 2413 from Playwright 1.66.1, on a Linux computer

## Question

On GitHub, the test “who goes from the field into the tool writes there, also when the port tells of the press late” failed once in Chromium. The tool's field had “da Lovelace” instead of “Ada Lovelace”. Since [experiment 155](0155-the-words-typed-after-a-press-in-a-tool.md), Flab should hear of such a press before it takes the keyboard out of the tool. Was it only the test, or can a person lose a letter too?

**Short answer:** it was Flab, and a person can lose one, but seldom. In Chromium the word of the press nearly always came too late, so Flab still took the keyboard out of the tool and gave it back 1 to 7 ms later. The letter was typed in between and went to no field. A person types that soon only if Flab's page stands still for a moment. Now Flab waits up to 50 ms for the word.

## Setup

- A copy of the failed test with a log of every press, key, change of focus and message, in Flab's page and in the tool's. It presses the mouse and types at once, as the test does.
- The same where Flab's page is busy for up to 30 ms again and again, where it stands still for 150 ms whenever its window loses the keyboard, and where the first key comes 100 ms after the press.
- Commit `3db42f4` without and with the repair.

## Result

**What the log shows,** in milliseconds after the press, from one run in Chromium:

| When | What |
| --- | --- |
| 1.3 | The tool's page gets the press, and Flab's script there sends the word |
| 1.9 | Flab's window loses the keyboard to the tool. Flab has no word of a press, and sets a timer that is due at once |
| 3.7 | The timer: Flab puts the keyboard on the first line of its own part |
| 5.1 | The word arrives, and Flab gives the keyboard back |
| 5.6 | The key “A” arrives in Flab's page, where nothing takes it |
| 36.9 | The next key arrives in the tool |

In the first 9 runs of this kind, Flab took the keyboard out in 8. In WebKit it did so in none of 9: there the word came before the timer. That is why experiment 155, which counted in WebKit, didn't see it.

**What gets lost.** A key right after the word is lost alone. A key between the timer and the word tells Flab that the person is in Flab, so the keyboard isn't given back and all the words are lost. None of them was in Flab's field.

| The tool got all of “Ada Lovelace” | Without the repair | With the repair |
| --- | --- | --- |
| Chromium, the key at once | 10 of 21 | 12 of 12 |
| Chromium, the key at once, the page busy again and again | 10 of 30 | 15 of 15 |
| Chromium, the key at once, the page stands still for 150 ms | 1 of 6 | 6 of 6 |
| Chromium, the key after 100 ms, the page stands still for 150 ms before the timer | 0 of 6 | 6 of 6 |
| Chromium, the key after 100 ms, the page stands still for 150 ms when it takes the keyboard out | 6 of 6 | 6 of 6, it never took it out |
| Chromium, the key after 60 ms, the page busy again and again | 9 of 9 | not run |
| WebKit, the key at once | 9 of 9 | 9 of 9 |
| WebKit, the key at once, the page busy again and again | 9 of 9 | 9 of 9 |
| WebKit, the key after 100 ms, the page stands still for 150 ms before the timer | 6 of 6 | 6 of 6 |

The first two rows without the repair are two rounds together. They differed much: 2 of 9 and 8 of 12, then 2 of 15 and 8 of 15. So how often a letter is lost depends on the moment, and these numbers don't say how often it happens elsewhere.

At the pace of a person, a letter was lost only when the page stood still just then.

**In the test that failed,** there was no such log. The value is the same as in the runs above, and nothing else was found that gives it, so this is very likely the reason and not proven.

## What follows

- **Flab waits up to 50 ms for the word** before it takes the keyboard out, if the last key in Flab's field is more than 0.4 seconds ago. In all runs with the repair the keyboard never left the tool. Where the page didn't stand still, the word came at most 37 ms after the keyboard.
- A tool that takes the keyboard by itself has it for those 50 ms instead of about 2. What it asks for in that time waits until Flab has decided, and giving the keyboard back and taking it again gets it no more time. Within 0.4 seconds of a key nothing changed, because no person can have gone there, and the next key may come at any moment.
- A new test holds the word back for 20 ms. Without the repair it failed in 4 of 4 runs in Chromium and 3 of 3 in WebKit.
- The test “who writes and then goes back to another workspace types in the tool they press there” now has the word 20 ms late too. It pressed in the tool within 0.4 seconds of a key, where Flab doesn't wait, and so failed in 4 of 4 runs also with the repair. No person goes back and presses that soon, so the test now pauses for 0.6 seconds after the key, as others there do. With that it passed in 6 of 6 runs in Chromium and 4 of 4 in WebKit.
- A word that comes later than 50 ms, from a tool whose page is busy, still comes too late. Then the keyboard goes out and back as before.

## A tool that takes the keyboard again and again

2 January 2027. The first repair waited each time the keyboard went into the tool, so a tool that took it in a loop had it nearly all the time. Measured with a press in the tool, two letters in Flab's field, a pause of 0.6 seconds, the loop, and 0.15 seconds later 37 letters, 40 ms apart. Four runs each, and three where it says 111: in the fourth, Playwright got no answer to a key.

| Letters that the tool got, by how often it takes the keyboard | Waits each time | Waits once after a key |
| --- | --- | --- |
| Chromium, every 5 ms | 22 of 148 | 0 of 148 |
| Chromium, every 20 ms | 4 of 148 | 0 of 148 |
| Chromium, every 100 ms | 1 of 111 | 3 of 111 |
| WebKit, every 5 ms | 56 of 148 | 0 of 148 |
| WebKit, every 20 ms | 8 of 148 | 0 of 148 |
| WebKit, every 100 ms | 1 of 148 | 1 of 148 |

- **Flab now waits only once after each key or press in its part.** That alone wasn't enough: with a loop of 5 ms, the tool still got one to four letters in 4 of 6 runs. Without any wait, as in commit `e23387e`, it got one or two in 5 of 10. It has the keyboard for some milliseconds before Flab takes it out, and a letter can come just then.
- **So it also counts against a tool if it takes the keyboard again within 50 ms of losing it,** which no hand can do. The third time stops it, before anybody types on.
- A tool that waits longer in between can still get a single letter, as it could before the first repair. The next letters reach Flab's page, and then the tool is stopped.
- If the person pressed in another tool than the one that took the keyboard, Flab took it out of that one too, and for good. Now it stays there, or comes back when Flab hears of the press late.

## The same sign with another cause

2 January 2027. In the tool Change, `Enter` after `Shift+↓` once did nothing in a run of 164 page tests, which looked like a word that came too late. With a record of every key and focus, 11 workers and 33 runs, it happened 10 times, and the keyboard never left the tool. The news that a comment was removed at the field arrived about a millisecond after the arrow. The tool drew that line again, so the number with the keyboard was gone, and `Enter` went to the page of the tool. Somebody who writes a comment below such a line would have lost letters in the same way.

- **The tool now gives the keyboard to what took the place** of the element that had it, in the same moment.
- After that, all 33 runs passed.
- If the keyboard is somewhere else when the lines are drawn again, such as in another window, it is on the same line when somebody comes back. A new test does that.
- A lost `Enter` on the line of the steps, 4 of 33 runs, was this guard after all, and right. That test put the keyboard into the tool by script without any press, so Flab took it back after 50 ms. It presses there first now.

## Repeat it

`pnpm build:tests`, then in `ui/`: `FLAB_WEBKIT=1 pnpm exec playwright test tests/core/making.spec.ts tests/core/talk-tricks.spec.ts --project=webkit --project=core -g "the first letter is in the tool|waits for the word" --repeat-each=4`. To see the first one fail, take `host.ts` and `talk/keyboard.ts` in `ui/shell/src` from commit `3db42f4`.

**Not tested:** Firefox, Safari, Flab's own window, a real finger, a real person, and how often a page stands still at that moment in daily use.
