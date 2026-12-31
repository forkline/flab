# 121. Why did a press on “Share with your team” do nothing?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test of a connection whose reply is lost](../../ui/tests/core/connections.spec.ts), in WebKit. “Review” never came. The page was still the list, and the link “Share with your team” had the keyboard. Did the link not work?

**Short answer:** Flab was at fault. The link moved down as it was pressed. A line that says how many were found came above the buttons, when Flab had asked the service.

## Setup

- The page of the failed test.
- A test that holds back Flab's answer to the look at the connections.

## Result

- A line of the list can be opened before Flab has asked the service. Then it had its buttons and no sentence.
- When the answer came, “1 found” and the date came above the buttons, and they moved down by 38 px, at 1360 and at 390 pixels wide.
- With the answer let through between the two halves of a press on the link, the link had the keyboard and the list stayed, in both browsers. That is the page of the failed test.
- A person who pressed in that moment saw nothing happen. A press just after it, at the place that they had aimed at, met what had moved down to there. None of the buttons of such a line allows anything: “Allow…” is there only while Flab asks the service nothing.
- The sentence has come above the buttons since Settings got its six parts, in `bdaa51f` of 28 December 2026. The page before it had no such sentence.

## What follows

- A connection that Flab asks for tickets has its sentence from the start: “Asking…” until the answer is there.
- A new test holds the answer back and compares where the link is. It fails without the change, in both browsers.
- A service that doesn't answer still moves the buttons, because what it says is as long as it is.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/connections.spec.ts --project=core --project=webkit -g "stay where"`, with and without the change of the list.

**Not tested:** Firefox and Flab's window.
