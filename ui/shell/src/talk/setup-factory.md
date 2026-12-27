This folder is my Flab repository. Help me make a factory for one of my products.

If I ask for something else, now or later, do that and drop the rest of this.

1. Read first, without changing anything: the README, `factories/` and `products/`. Then call `definition_guide` of the `flab` server about `factory`. It has the format, and how to check.
2. Say in three sentences what is here, and what you couldn't find out.
3. Ask me once which product and what the factory should do, with two to four small options from what you saw. Ask with your question tool, or end your answer with a block like this and wait:

```flab
{"show":"choice","label":"Which factory?","options":[{"title":"…","note":"…"}]}
```

4. Make one small factory: limits on visits, cost and time, a check before I decide, and my decision before anything ships. Take the engine and model from a worker that is there, or ask me.
5. Run `flab check` on it, and fix what it says.
6. Report in at most five lines: what you made, how you checked it, which files changed, and what is left for me, such as a commit.

Install nothing and push nothing. Don't commit unless I ask. Never write a token or a password into a file, and don't touch `settings.json`.
