# 106. Why did two buttons of Today jump on a phone?

31 December 2026 · WebKit and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks on main failed in [the test that nothing on Today moves while it loads](../../ui/tests/core/today-still.spec.ts), in WebKit at 390 × 844. "New work item" and "Commands" moved 102 px to the right after they could be seen. What came or grew? Is it from the last change, and can a person see it?

**Short answer:** the link to Setup grew, while it was not seen yet. A person sees the two buttons jump, in any browser, at some widths of a phone.

## Setup

- The test as it is, 8 times, and then with `api/ready` held back, noting where everything in the heading is before and after.
- The same on the commit before, `b6ad981`, and on other widths, on Today, Work and Runs, with one product and with two.

## Result

- It was no chance: at `a290c01` the test failed 8 times of 8 in WebKit, and twice on GitHub.
- Until Flab has said what is left to set up, the heading has the link "Settings", 90 px wide and not yet seen. Then it is "Setup 1 to do", 139 px.
- The two buttons stand before that link, and the title takes the room that is left. "Settings" fitted on their row and "Setup 1 to do" didn't, so the title grew by the 102 px that "Settings" and its gap had taken.
- On `b6ad981` the test passed 8 times of 8. There a row needed 374 px and a phone of 390 px had 350. The last change made the page's padding and the title's least width smaller: a row needs 354 px and has 354, with less than a pixel to spare.
- The fault is older than that change. On `b6ad981` the buttons jumped the same way at 430 px.
- Chromium passed at 390 px only because its scrollbar in the tests takes 15 px of the page. At 430 px it moved the buttons too. On a phone, the scrollbar lies over the page.
- The same heading moved them on Runs when the products came, and on Work with two products.

## What follows

- On a phone, what comes after the two buttons has a row of its own, from the start. They stand where they are whatever Flab answers, at every width.
- Hiding what isn't known yet keeps its place, but not its size. What a person can already see may not stand where that size counts.
- Two tests hold back an answer, on Today and on Runs, and compare where the buttons are. They fail without the change in both browsers, and don't depend on which answer is first.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/today-still.spec.ts`, with and without the change of the page.

**Not tested:** a phone itself, Flab's window and Firefox. On Runs, the row with "Start a run" comes when the products are read, and what is below it moves down then. It did so before up to about 430 px, and now does so also on wider screens of the phone's layout, where that button stood beside the two.
