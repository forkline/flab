# 124. Why did “Add to the menu” go away before the press?

31 December 2026 · Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test of somebody else's file](../../ui/tests/core/setup.spec.ts) where Flab's menu entry belongs. The button “Add to the menu” was there, the test wrote the file and pressed, and the button was gone. Can the page lose it for a person too?

**Short answer:** no. The test was at fault. It wrote the file while a look of the page was still to be answered, and the page showed what that look found.

## Setup

- The page of the failed test.
- A probe that held back one `GET /api/ready` which the page sent before the test took over its answers, and let it through after the file was gone.

## Result

- With that look held back, the test failed as on GitHub in 3 of 20 runs: the same wait for the button, and the same page.
- The order in a failed run: the late look reached Flab after the file was gone, so it brought the button. The test wrote its file. The next look, the first that the test answered itself, reached Flab after that. So the answer that the test kept already had the file.
- The page looks again for many reasons: the window comes to the front, or a list that it shows is read again. A test can't say which look is the last one.
- A person loses the button only once a file is there, which is right: an answer never takes the place of a newer one, because the page asks one look at a time.
- The test had a form of this from the beginning. Commit `4783aeb` closed it, by writing the file while the press was on its way. Commit `721e971`, later the same day, went back to keeping an answer.

## What follows

- The file comes while the press is on its way, so no look before it can see the file. No answer is kept any more.
- The test holds a look back over the removal and looks once more right before the press. With the file written before the press instead, it failed in 20 of 20 runs. As it is, it passed 20 of 20.
- One narrow case stays. After a refused press, the page reads until no look is asked for. If the file is moved away before the last of these is answered, the page still says that it isn't Flab's, until the next press. A person would have to move it within the time of one look. A probe with that look held back showed it. Not changed.

## Repeat it

`pnpm build:tests`, then in `ui/`: `pnpm exec playwright test tests/core/setup.spec.ts --project=core -g "somebody else" --repeat-each=20`. To see it fail, write the file right after the button is visible, and not in the route of the press.

**Not tested:** Firefox.
