# 101. What sets off WebKit's notice about a ResizeObserver?

30 December 2026 · WebKit 2413 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0057](../decisions/0057-the-field-is-flabs.md)

## Question

A test of Setup failed once in the checks: the page had thrown "ResizeObserver loop completed with undelivered notifications." Does Flab change a size inside a `ResizeObserver` without need?

**Short answer:** no. It comes from the observer that says how high a tool is, and that one changes nothing.

## Setup

- The test "a product with several repositories has one row, and Setup opens", many times over, four at once.
- `ResizeObserver` wrapped in the page and in every tool, to write down what each one was told and when.
- On the computer, Ubuntu's `libicu74` beside Playwright's WebKit, which looks for it.

## Result

- It happens rarely: once in 300, and not at all in two later runs of 900.
- It came from the frame of a tool on Today, the agenda, and not from Flab's page, after the page had gone on to Setup. The tool itself is only told "Script error.", and the test gets the whole sentence.
- Right before it, that frame's only observer ran: the one of the [tool package](../../ui/tool/src/index.ts) that says how high the tool is. Its callback reads the width of the frame and the height of the page, and sends the height to Flab's page. It writes nothing there.
- In one failure, what the observer watches was 70 pixels high at the notice, although it had just been told of 109 pixels of content. The frame was as wide as before. Why the height differed isn't known.
- Writing nothing is enough to get it: when the wrapper read the layout after the callback of a tool that wasn't shown, the notice came again and again, from four tools.

## What follows

- It is harmless: the browser tells the new size in the next frame, and the tool says its height then. The tool package already [leaves it out](../../ui/tool/src/index.ts) of what a tool reports.
- Flab's code stays. The tests ask `errorsOf` in `ui/tests/core/base.ts` for what a page threw, which in WebKit leaves out this one sentence and nothing else.

## Repeat it

In a test, keep every `pageerror` of the page, and run `FLAB_WEBKIT=1 pnpm exec playwright test --project=webkit -g "has one row, and Setup opens" --repeat-each=900`.

**Not tested:** Firefox, and the WebKit of the desktop app.
