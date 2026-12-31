# 107. Why was a short command cut under its answers?

31 December 2026 · WebKit and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks on main failed once in [the test that a short command can be read and allowed without scrolling](../../ui/tests/core/talk.spec.ts), in WebKit at 390 × 420, a phone with its keyboard open. Of the folder in which the command would run, 18.25 px of 32.75 were in sight. Can a person allow what is cut, and does it pass by itself?

**Short answer:** it stays until the person scrolls, and "Allow" counts meanwhile. All of it had been in sight before, at the full height of the phone. The card kept the place of a line that nobody could see.

The same line had a second fault, found later that day: while it could be seen, it could itself keep the end of a command out of sight that would fit without it. "Allow" then waited until the person scrolled. [Both are repaired](#the-second-fault).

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

## The second fault

After that change the same test failed once more on GitHub, in WebKit at 390 × 420, in another way: "Allow once" didn't count for 20 s. The page that the run saved still showed "Scroll to its end to allow it". This record had named the case as one that is still so: the question comes in the moment with too little room, and the keyboard is open before the end was ever in sight.

- At 420 px the end of this command is 6 px above the answers. The line takes 26 px, so with it the end is under them. The card waited for the end, and the line that said so kept it away.
- A new test makes it on purpose: 380 px while the question comes, and then 420. Without the repair it fails in Chromium and WebKit just as the test on GitHub did.
- The moment didn't come by itself on the local computer. With the keyboard open before the question came, "Allow once" counted 20 times of 20 in each browser, also without the repair. So that GitHub's run went through this moment is concluded from its saved page, and not seen.

**What follows:** while nobody has scrolled, the card looks whether the end would be in sight without the line, and then drops it. "Allow" counts only once the end is in sight in the card as it is then, and the answers wait after their move. With the repair the new test passed 5 times of 5 in both browsers, and the test from GitHub 20 times of 20 in WebKit.

A command that doesn't fit without the line either still has to be scrolled to its end. A second new test holds that with a command that is one line too long. It passes without the repair too, so it guards the rule and proves nothing about the fault.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/talk.spec.ts --project=webkit -g "keeps no place|out of sight"`, with and without the changes of the card.

**Not tested:** a phone itself, Flab's window and Firefox.
