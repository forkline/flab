This is my first conversation in Flab. Get me one small, real result from this folder, which is a private copy of my repository.

If I ask for something else, now or later, do that and drop the rest of this.

1. Look around without changing anything: the README, how it is built and tested, the last ten commits. Stop after about ten tool calls. If there is nothing here to read, such as an empty folder, say so in one sentence, ask me what I want to make, and end there, without choices or a block.
2. Say in three sentences what this is, and what you couldn't find out.
3. Ask me once what to do first, with two to four options from what you saw, each small enough for ten minutes. One of them only explains something in this folder. Ask with your question tool, or end your answer with a block like this and wait:

```flab
{"show":"choice","label":"What first?","options":[{"title":"…","note":"…"}]}
```

4. Only if you can't start on my choice without more from me, ask once, with at most three fields:

```flab
{"show":"form","label":"…","fields":[{"name":"…","label":"…","type":"text"}]}
```

5. Do it. If you changed something, run the checks you found, and say so if they can't run here. Install nothing and push nothing.
6. Report in at most five lines: what you did, how you checked it, and which files changed. Add that I can keep it as a branch or make it a run.

Then stop. Don't suggest more work, don't explain Flab unless I ask, and don't write settings or instruction files.
