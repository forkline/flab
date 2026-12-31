# 107. Why was a short command cut under its answers?

31 December 2026 · WebKit and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks on main failed once in [the test that a short command can be read and allowed without scrolling](../../ui/tests/core/talk.spec.ts), in WebKit at 390 × 420, a phone with its keyboard open. Of the folder in which the command would run, 18.25 px of 32.75 were in sight. Can a person allow what is cut, and does it pass by itself?

**Short answer:** it stays until the person scrolls, and "Allow" counts meanwhile. All of it had been in sight before, at the full height of the phone. The card kept the place of a line that nobody could see.

## Setup

- The test as it is, and a probe that noted the sizes of the card and the room around it, at 640 and then 420 px, and every time the card looked for its end.
- A new test that makes the moment on purpose: 380 px while the question comes, then 640, then 420.

## Result

- The test failed 4 times of 20 on the local computer, each time with 18.25 px. With the repair it passed 20 times of 20.
- Where it failed, the question came while a phone still had Flab's heading and the row of pages around the conversation, 403 px of 640. A conversation gets the whole screen a moment later.
- In that moment the end of the card was under the answers, so the card said "Scroll to its end to allow it". "Allow" didn't count.
- Then the conversation had the whole screen, the end came into sight, and "Allow" counted. The line turned into "That is all of it", which isn't shown but keeps its place, so that no answer moves under a finger.
- The card was 26 px taller for it. At 420 px it didn't fit any more, and the answers, which stay at the bottom, covered the lower half of the folder. 2 s later nothing had changed. The new test shows the same in Chromium.
- The command itself was in sight. A longer one would have lost its last lines to the same 26 px.
- "Allow" counts once the end was in sight, and stays so when the room gets smaller. That held here: before the keyboard, the whole card was on the screen.

## What follows

- A line about scrolling keeps its place only if somebody scrolled. If the end comes into sight by itself, the line goes. The answers move then, and wait as after every move.
- The new test fails without the change, in both browsers.
- The line that keeps its place is as old as Flab. Until [the conversation got the Work page](https://github.com/forkline/flab/pull/43), it could be read. That change hid it once everything was in sight, and gave a conversation the whole screen of a phone, which is the moment here.

**Still so:** if the question comes with the keyboard open and in that very moment, the line stays until the end is in sight. Then "Allow" doesn't count before the person has scrolled, and the card says so.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/talk.spec.ts --project=webkit -g "keeps no place"`, with and without the change of the card.

**Not tested:** a phone itself, Flab's window and Firefox.
