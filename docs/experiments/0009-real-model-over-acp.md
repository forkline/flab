# 9. Does a real model work over ACP?

23 December 2026 · OpenCode 2.6.6 with a hosted model · Led to [0004](../decisions/0004-factories-in-yaml.md#limits)

## Question

The other tests use a fake model. Does the whole path work with a real one, and what does it report?

## Result

- Choosing the model, sending a prompt, following a command and reading the answer all worked.
- The provider reported a cost of **0** although it used tokens. Zero doesn't mean free.
- Usage arrives in two places: context size and cost while the turn runs, and token counts at the end of it.
- Tokens read from the provider's cache are counted apart. In one turn: 13,875 input, 13,248 cached, 40 output and 43 thought, which add up to the reported total of 27,206.
- After the connection was closed in the middle of a command, a new process could load the session, and the model knew that its command had been interrupted.

## What follows

- `tokens` is a limit of its own, next to `cost`.
- A cost of zero with tokens used is shown as unknown.

**Not tested:** how other providers report cost.
