# 160. Why didn't a place stay chosen that was chosen right after the page opened?

1 January 2027 · Chromium and WebKit from Playwright 1.66.1, on a Linux computer

## Question

The test “in my own folder, the page says so in quiet words” in [talk.spec.ts](../../ui/tests/core/talk.spec.ts) failed once on GitHub. It had chosen a place before. Did the page forget the choice?

**Short answer:** yes. One can choose as soon as the page knows the products. What is in the folder is asked only once Flab's events come, and the first look cleared what had been chosen until then.

## Setup

- The code of the form, and the page as it was when the test failed. That run kept no list of its requests.
- A test that keeps one answer of Flab back, opens the page again, chooses a place, lets the answer go and reads the line below the field. It did so for each of the 19 addresses that the page asks when it opens.

## Result

| Answer that came late | The choice after it |
| --- | --- |
| `/api/events` | Back to the default, in 3 of 3 tries: 2 in Chromium and 1 in WebKit |
| `/api/here`, `/api/products` | There is nothing to choose before they come |
| The 16 others | Stays |

- The form took the first look at a folder for a change to another product, because it had looked at none before.
- That this is what happened on GitHub is inferred. The page looked like it, and nothing else that was tried brings it about.

- Reading the code for other ways to the same fault found three. The repository went back to the product's first one when Flab had been away. What was known of one product counted for the next one until the events came. And a first message that nobody had answered for went out again with the earlier choice, also if another one was made meanwhile.

## What follows

- A choice belongs to the product that it was made for. Only a change to another product clears it, and not the first look. The repository stays too.
- What the page sends by itself is only what it still shows ([0055](../decisions/0055-where-a-conversation-works.md#what-you-chose-stays-chosen)).
- There is a test for each of them. They hold answers of Flab back, or stop it and start it again.

## Repeat it

In `ui/`: `FLAB_WEBKIT=1 pnpm exec playwright test tests/core/talk.spec.ts --project=core --project=webkit -g "stays? chosen|first message"`.

**Not tested:** Firefox, and how long the events take to come on a slow connection to Flab.
