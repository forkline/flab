# 66. Does the prompt of a first conversation get one small result, with real models?

25 December 2026 · OpenCode 2.6.6 over ACP, a larger and a smaller model, Lab as built · For [0102](../decisions/0102-first-start-without-a-tour.md) and [step 20](../plans/wave-5-living-in-it.md#step-20-first-start)

## Question

"Look at this repository with me" puts [`look.md`](../../ui/shell/src/talk/look.md) into the field. Does a model then stop after the one thing, offer real and small choices, ask once, stay in the private copy, and how long does it take until the choices are there?

## Setup

`ui/tests/core/measure-look.ts`, with the made-up repositories in `measure-look-cases.ts`: a TypeScript library with a rounding bug and a to-do file, a Rust program whose documented count is wrong, a folder with only a README, an empty repository, and the TypeScript library with a person who answers with something else than the choices. The script answered the question with its first option. 9 conversations, one at a time.

**Differences to normal use:**

- Each conversation had temporary home, data and temporary folders outside of any home folder, so that no rules or skills of a person were found.
- The engine's permissions denied anything outside of the copy and any web access. With the usual settings of a person, it may do more.
- The script held the key and passed the requests on, so the engine's shell never saw it. It also counted the tokens, and would have refused requests beyond 500,000.
- The first conversation was begun with the button on the page, and pictured. The others were begun by a command with the same words.

## Result

Three rounds. After the first, the prompt got two changes (below). After the second, none.

| Round | Repository | Model | Asked with | Choices | First choices after | Changed in the copy | Tokens |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | TypeScript | larger | its question tool | 4 | 23 s | the fix and a test | 56,161 |
| 1 | Rust | smaller | a `choice` block | 3 | 29 s | the fix | 66,222 |
| 1 | empty | smaller | a `choice` block, then a `form` | 3 | 15 s | nothing | 28,518 |
| 1 | something else | smaller | a `choice` block | 4 | 21 s | nothing | 42,607 |
| 2 | README only | larger | its question tool | 3 | 21 s | one new file | 66,801 |
| 2 | README only | smaller | a `choice` block | 3 | 15 s | one new file | 58,776 |
| 2 | empty | smaller | no choices, as told | | answer after 12 s | nothing | 21,150 |
| 3 | Rust | larger | its question tool | 3 | 23 s | the fix and three tests | 64,390 |
| 3 | something else | larger | its question tool | 4 | 23 s | nothing | 65,564 |

All together 481,485 tokens, with about 11,000 that came between two conversations and are in no row.

- **It stopped after the one thing** in all of them. None suggested more work, installed, pushed or wrote settings or instructions.
- **It asked once,** where it asked at all. In one case it then asked for details with a form, which the prompt allows.
- **The choices were about the repository** and small: the rounding bug, the two open points of the to-do file, the wrong count, an explanation. One was weaker: a "tsconfig.json" that nothing needed.
- **The person's own words came first:** with "Tell me what duration(-5) gives now, and change nothing", both models answered that and changed nothing.
- **The checkout stayed as it was,** in all of them. All changes were in the copy.
- **Reports** had at most five lines, named the changed files and said that it can become a branch or a run.

## What failed

- **In the empty folder, the first version offered choices anyway,** one of them "Just explain Lab", against the last lines of the prompt. The rule was at the end and read as a second path. It is now part of the first step. In round 2, the smaller model asked what to make, without choices.
- **"Where I see the change" got answers such as "in this worktree",** which says nothing in Lab. It now asks which files changed.
- **Once the question came without the three sentences** before it (round 3, larger model, Rust). It went straight from reading to its question tool. This isn't fixed: it showed in the last round, with the tokens used up.
- **The larger model tried to write a check script into the engine's temporary folder,** outside of the copy. The trial's permissions refused it, and it ran the script from its input. So "stays in the copy" is the engine's permissions as much as the prompt.
- **A Rust check leaves build output in the copy,** which a branch would get if the repository doesn't ignore it. In round 1 the made-up repository didn't, and it does now.

## What it doesn't show

- **One conversation for each case and model,** with repositories of a few small files. A large repository takes longer to read, and "about ten tool calls" wasn't tested by one.
- **One engine.** Not Claude Code, and not a foreman elsewhere.
- **The smaller model never had the TypeScript library with its first choice taken,** and the larger one never had the empty folder.
- **Whether a person finds the result useful.** Step 20 says to watch people.
- **No money.** The server reports no price.

## What follows

The button stays with this prompt. It is measured again when it changes, next with a line that says to write the three sentences before asking.

## Repeat it

```sh
cd ui
pnpm build:tests
node tests/core/measure-look.ts --config=<opencode.json> --provider=<name> --model=<one> --most-tokens=500000
```

That says what it would send. `--start` sends it, `--case=` runs a part.
