# 104. Why did "Start a run" lead to "Add a product"?

31 December 2026 · Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks on main failed in the test of what was typed and not sent. After the command "Start a run", the field "What to do" never came. The commit before had passed. Is the test at fault, Flab, or the change in between, which [tells a press by its kind](0103-presses-that-flab-wasnt-sure-of.md)?

**Short answer:** Flab, and not the change in between. A run that was asked for before the products were read took them for none.

## Setup

- The page snapshot of the failed job.
- The steps of the test, with `api/products` held back until after the command.

## Result

- The page at the failure was not Today or Runs with a dialog that didn't open. It was Settings, with "Add a product" open, although the list above it has the product.
- `startRun` asked whether the list of products has one. While the list isn't there yet, it has none, so it went where the first product is added.
- With the list held back, the steps of the test ended on the same page, in the same state. After the repair they pass.
- The command ran, so the press that chose it counted.

## What follows

- Only a list that has been read, or Flab saying that there is no repository, means that there is no product.
- The form opens at once, says that Flab is still reading the products, and takes what is typed. It chooses a product when they come. If there is none after all, the person gets to where one is added.
- A tool that asks to start a run gets the same answer, and isn't told that there is no product before that is known.
- Checking a pull request here had the same fault, and its form waits in the same way.
- A list that can't be read isn't called one that is still being read: both forms say why, and can try again.

A second failure was looked at, and not explained: in one local run, the test of a cancel with other workers than the listed ones saw two requests more than it makes. It passed 20 times after that. It now says where each request went.

## Repeat it

`pnpm exec playwright test tests/core/runs.spec.ts tests/core/check-here.spec.ts -g "products|asked (for )?before"`, with and without the change of the page.

**Not tested:** WebKit and Firefox.
