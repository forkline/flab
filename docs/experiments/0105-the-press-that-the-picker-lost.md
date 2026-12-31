# 105. Why did the other conversation get nothing in WebKit?

31 December 2026 · WebKit 2413 and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The test that nothing comes from another conversation failed once on main, in WebKit. After the press on the first conversation, the tool that follows had none of the words of its other agent for 20 seconds. The commit before had passed, and the change in between [puts a script of Flab's first in every tool](0103-presses-that-flab-wasnt-sure-of.md). Can that script make a tool get nothing, or start too late?

**Short answer:** no, and the fault is in the test. Its picker made all its buttons anew each time it read the list of conversations. A press whose button is taken away before it ends is no click, so the tool stayed on the second conversation. That one has no other agent, so "nothing" is what it rightly shows.

## Setup

- The log and the page of the failed job.
- The steps of the test, with the mouse held down on a button while the list is read again.

## Result

- At the failure, the tools had loaded, and the tool that follows had shown what was said in the second conversation.
- The list is read again also when nothing that the picker shows changed, such as when a turn ends.
- With the mouse held while the picker made its buttons anew, the test failed in the same line with the same message. It did so on the commit with the script and on the one before.
- The test didn't see that the press was lost. It waited for the tool to be ready, which it still was for the second conversation.
- After a press that counted, the tool was not ready when looked at right after, 20 of 20 times. So the test would have waited there, if the press had reached the tool.
- As it was, the test passed 20 of 20 times in WebKit here. In 20 other runs the press took a millisecond or less, and the picker had last made its buttons 130 ms or more before it. A failure needs a list that is read just then.

## What follows

- The picker makes its buttons anew only when one of them would differ. Otherwise they stay.
- The test waits until the tool has the conversation that was pressed, and then until it is ready. A lost press shows there by the other title.
- A new test holds a button down while the list is read again. It fails in WebKit and in Chromium with the picker as it was.
- A tool of anybody's that builds its page anew at each reading loses presses in the same way.

**Not known:** the files of the failed job don't say which conversation the tool had, or when the list was read. That the press was lost there is concluded from the above, not seen.

## Repeat it

In `ui/tests/core/following.ts`, take out the line that leaves the picker when nothing changed, and run `pnpm exec playwright test tests/core/following.spec.ts -g "a press in the picker"`, also with `FLAB_WEBKIT=1` and `--project=webkit`.

**Not tested:** Firefox, and the WebKit of the desktop app.
