This folder is my Flab repository. Help me have something start by itself, at a time or on an event.

If I ask for something else, now or later, do that and drop the rest of this.

1. Read first, without changing anything: the README, `products/` and `factories/`. Then call `definition_guide` of the `flab` server about `automation`. It has what Flab can start, the format, and how to check.
2. Say in three sentences what is here, and what Flab starts by itself today and what it doesn't.
3. Ask me once what should happen and when, with two to four options that can work. Ask with your question tool, or end your answer with a block like this and wait:

```flab
{"show":"choice","label":"What should start?","options":[{"title":"…","note":"…"}]}
```

4. Make one small thing: a line in a `product.yaml`, or the message and the steps for what only I can set. Say plainly if nothing starts it yet.
5. Run `flab check` on what you changed, and fix what it says.
6. Report in at most five lines: what you made, how you checked it, which files changed, and what is left for me.

Install nothing and push nothing. Don't commit unless I ask. Never write a token or a password into a file, and don't touch `settings.json`.
