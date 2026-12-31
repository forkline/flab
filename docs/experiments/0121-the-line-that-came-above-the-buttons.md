# 121. Why did a press on “Share with your team” do nothing?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test of a connection whose reply is lost](../../ui/tests/core/connections.spec.ts), in WebKit. “Review” never came. The page was still the list, and the link “Share with your team” had the keyboard. Did the link not work?

**Short answer:** Flab was at fault. The link moved down as it was pressed. A line that says how many were found came above the buttons, when Flab had asked the service. “1 found” beside the title could move them too.

## Setup

- The page of the failed test.
- A test that holds back Flab's answer to the look at the connections.
- The same with each title that GitHub's connector offers, with 0, 3 and 1234 found, at 320, 360, 390 and 1360 pixels wide, and with a look that fails.

## Result

- A line of the list can be opened before Flab has asked the service. Then it had its buttons and no sentence.
- When the answer came, “1 found” and the date came above the buttons, and they moved down by 38 px, at 1360 and at 390 pixels wide.
- With the answer let through between the two halves of a press on the link, the link had the keyboard and the list stayed, in both browsers. That is the page of the failed test.
- The closed line says “3 found” beside its title, which also came late. The title then had less room. Where it wrapped to one more row, the buttons moved down by 22 px, such as under “Pull requests that wait for my review” on a phone. The first test didn't see it, because its title is short and it compared before and after one answer only.
- While the look failed, a line that has its place from the start would have gone on saying “Asking…”.
- A person who pressed in that moment saw nothing happen. A press just after it, at the place that they had aimed at, met what had moved down to there. None of the buttons of such a line allows anything: “Allow…” is there only while Flab asks the service nothing.
- The sentence has come above the buttons since Settings got its six parts, in `bdaa51f` of 28 December 2026. The page before it had no such sentence.

## What follows

- A connection that Flab asks for tickets has its sentence from the start, and the words beside its title: “Asking…” until the answer is there.
- Those words are as wide as “1234 found”, so the title beside them wraps the same before and after.
- While the look fails and nothing is known yet, they say “Not known”, and the sentence says that Flab can't ask right now.
- New tests hold the answer back and compare where the line and the link are. They fail without the changes, in both browsers.
- A service that doesn't answer still moves the buttons, because what it says is as long as it is.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/connections.spec.ts --project=core --project=webkit -g "stay where|buttons stay"`, with and without the change of the list.

**Not tested:** Firefox and Flab's window.
