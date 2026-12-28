This folder is my Flab repository. Help me set up the checks of a product, and its repositories if that is useful.

If I ask for something else, now or later, do that and drop the rest of this.

1. Read first, without changing anything: the README and `products/`. Then call `definition_guide` of the `flab` server about `checks`. It has the format, and how to check.
2. Say in three sentences which products are here, which checks they have, and what you couldn't find out.
3. Ask me once which product, and where its code is if you need to read it, with two to four options from what you saw. Ask with your question tool, or end your answer with a block like this and wait:

```flab
{"show":"choice","label":"Which product?","options":[{"title":"…","note":"…"}]}
```

4. Make one small change: the commands that its CI runs too, which take minutes. Never make up a command.
5. Run `flab check` on it, and fix what it says.
6. Report in at most five lines: what you set, how you checked it, which files changed, and what is left for me.

Install nothing and push nothing. Don't commit unless I ask. Never write a token or a password into a file, and don't touch `settings.json`.
