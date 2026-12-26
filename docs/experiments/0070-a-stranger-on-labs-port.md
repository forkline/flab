# 70. What does a program hear that takes the port of a page that is still open?

25 December 2026 · Chromium 161 from Playwright 1.66.1 and Firefox 162.0.1, without a window, on Linux · For [0027](../decisions/0027-signing-in-a-page.md)

## Question

Lab ends, and another program listens on its port. Lab's page asks whoever is there to prove that it knows the page's key, before it sends anything. Is that enough? A browser keeps connections and repeats requests by itself, and the page doesn't see either.

## Setup

Small servers take turns on one port, and each writes down what it hears. The first one stands for Lab, the second for the stranger, and the third for Lab after its next start. The page is a few lines that send a question first, and then a request with a secret.

- **Kept connection:** the stranger answers one question, stops listening, and keeps the connection. Then Lab starts, and the page asks again. The stranger can pass that question on to Lab, whose answer is right.
- **Repeated request:** the first server has a request that it hasn't answered. It stops listening, the stranger starts, and then the first server's connection breaks.

## Result

Both browsers did the same, unless the table says so.

| | What the stranger heard |
| --- | --- |
| Kept connection, all requests alike | The next question **and the secret after it**, although Lab had the port again |
| The question sent with `credentials: 'omit'` | The next question. The secret went to Lab. |
| Repeated request, on a connection that was used before | **The whole request again, with the secret**, also a `POST` with its content |
| The same, when each answer says `Connection: close` | Chromium: nothing. Firefox: a `GET`, but no `POST`. |

With the real page and Lab, on a busy computer, two rounds each:

| | Before | After |
| --- | --- | --- |
| A question, median of 100 | | 1.4 and 1.5 ms |
| A small request, median of 100 | 1.5 and 1.7 ms | 2.0 and 2.2 ms |
| A reload until the title is there, median of 9 | 145 and 170 ms | 86 and 108 ms |

A reload is no slower. It now asks for its scripts together with the rest and not after it, which may be why it was quicker.

## What follows

A right answer says who has the port, and not who is at the other end of each connection. So the proof alone doesn't protect the key:

- The page sends a pass that counts for one `lab serve`, and never the key. What a stranger hears from a repeated request is worth nothing by then.
- Questions go without credentials. Browsers use the connections of such requests for no others.
- Lab closes each connection to the page's address after one answer, so a browser has less to repeat.

## Repeat it

Make such servers with Node's `net`, because `http` closes connections that nobody uses when it stops listening. `ui/tests/core/stranger.spec.ts` does the first part with the real page and Lab.

Not tested: Safari, a real second user, and how often a stranger wins the race for the port.
