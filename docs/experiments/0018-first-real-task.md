# 18. What happens when Lab changes itself?

23 and 24 December 2026 · Lab at `8c71f74` · OpenCode 2.6.6 with a real model · Step 6 of the [plan](../plans/wave-2-real-run.md)

## Question

Can Lab make a small change to its own code with a real model, and what is confusing, slow or missing when it does?

## Setup

- The factory `feature`: build with the checks `test` and `lint`, then review, then a person decides. Without limits for tokens, cost or time.
- The builder and the reviewer used the same model. The reviewer used OpenCode's mode `plan`.
- The builder's prompt adds to the [example](../../examples/factories/feature/workers/builder.md): read `AGENTS.md`, never stop a process that you didn't start, and run the checks before you finish.
- The engine's own settings allowed everything, so it never asked for permission.

## Run 1: start a run from an existing work item

| Stage | Outcome | Time | Tokens in | Tokens out | All tokens, with those read from the cache |
| --- | --- | --- | --- | --- | --- |
| build | passed | 5 min 58 s | 161,923 | 9,404 | 2,410,757 |
| review | changes | 4 min 44 s | 89,289 | 3,342 | 463,090 |
| build | passed | 1 min 36 s | 94,401 | 2,209 | 910,658 |
| review | approved | 2 min 9 s | 128,190 | 3,129 | 2,211,677 |
| a person | reject | | | | |
| build | passed | 30 s | 90,283 | 329 | 338,798 |
| review | approved | 2 min 30 s | 78,323 | 2,651 | 385,434 |
| **All** | | **17 min 27 s** | **642,409** | **21,064** | **6,720,414** |

The provider reported no cost, so it's unknown. A person accepted the result, merged its branch, and all checks passed on `main`.

**What went well**

- The change does what was asked, with tests. Both stages kept to the task and to the rules about processes.
- The first review was right: one error said what was missing, but not how to give it. The builder continued its session and fixed only that.

- Sending it back worked. The person's message was to delete the core dump from below and to change nothing else, and the builder did exactly that.

**What went wrong**

1. **A core dump became part of the result.** A program that the engine had started, an MCP server from its own settings, crashed when the engine ended. It left 8.6 MB of its memory in the working copy. Lab collects every new file, so the file was in the diff and would have been on the branch.
2. **Lab sent part of it to the model.** The reviewer's prompt has the first 100,000 bytes of the diff, and those were mostly the dump. We decoded that part. It had no environment variables, keys or tokens. The rest of the file did have a token.
3. **The reviewer saw the file and approved.** It wrote that the file was "untracked, not part of the changes". That is true for Git but not for Lab, and Lab hadn't told it.
4. The page showed the file only as "new file", without saying that it was binary or how large.

**Also noticed**

- `lab show` lists what a running run is doing as "Unknown how it ended". The page doesn't.
- The tokens stay at 0 until the first turn ends.
- Lab shows about 642,000 tokens in, but counts almost 7 million against a limit, because most were read from the cache. A person who sets a limit has to know that.
- No agent used Lab's own operations (`read_run`, `read_evidence`).
- The last build only deleted a file, and still took 90,000 tokens in, because it read its session again.
- The reviewer ran the tests again, though their output was in its prompt.

## Run 2: a warning next to the question for binary and large files

From commit `69733ee`, with the same factory and the same checks. The change was read after each stop, and what was wrong went back with the answer.

| Stage | Outcome | Time | Tokens in | Tokens out | All tokens |
| --- | --- | --- | --- | --- | --- |
| build | passed | 14 min 55 s | 562,494 | 20,557 | 10,898,113 |
| review | changes | 3 min 34 s | 104,038 | 3,294 | 927,208 |
| build | passed | 2 min 36 s | 172,261 | 1,220 | 1,753,896 |
| review | changes | 2 min 17 s | 100,803 | 1,847 | 562,526 |
| build | passed | 1 min 56 s | 166,419 | 619 | 811,656 |
| review | changes | 4 min 34 s | 104,244 | 3,966 | 577,412 |
| build | passed | 14 min 45 s | 371,709 | 25,463 | 14,517,831 |
| review | changes | 1 min 56 s | 99,294 | 2,961 | 514,652 |
| build | failed | 4 min 53 s | 191,077 | 9,043 | 2,525,469 |
| build | failed | 1 min 40 s | 91,692 | 1,174 | 669,955 |
| build | failed | 1 min 57 s | 97,818 | 1,692 | 718,036 |
| build | passed | 57 s | 10,143 | 638 | 283,250 |
| review | approved | 3 min 36 s | 100,048 | 2,640 | 635,531 |
| ship | reject | | | | |
| build | passed | 2 min 35 s | 117,918 | 1,676 | 1,029,790 |
| review | changes | 3 min 18 s | 96,449 | 1,975 | 425,879 |
| build | passed | 4 min 43 s | 138,937 | 3,813 | 2,140,745 |
| review | approved | 4 min 50 s | 204,874 | 4,364 | 1,125,910 |
| ship | accept | | | | |
| **All** | | **74 min 59 s** | **2,730,218** | **86,942** | **40,117,859** |

The provider reported a cost only for the last review, so the cost of the run is unknown. It stopped five times at the limit of three visits for each stage, and each time the answer was to go on.

**What went well**

- The first version did what was asked for a normal file name, on the page and in `lab show`.
- Each time, the builder fixed what it was told, and nothing else.
- When the reviewer got points with an answer, it checked each one in the code and passed it on with file and line.
- The reviews found real mistakes: a field missing in the JSON that would have broken the page, names with spaces, and a missing test.

**What went wrong**

1. **The page was broken, and nobody saw it.** The product's checks were only `just test` and `just lint`, which don't touch the page. The builder wrote a browser test that could never pass, and said that everything was tested. The reviewer approved. Only the checks of the page, run by hand before accepting, showed that 19 of 174 tests failed.
2. **"Tests passed" said little.** They passed after every version, also when a changed file of 300 KB would have shown "23 bytes". The builder's own test expected the wrong number, so it only proved what the code did.
3. **Each review found one thing.** Names with spaces were called acceptable in the second review and a mistake in the third.
4. **A mistake in Lab itself used up three builds.** After two quick saves, Lab could remove the newest version of a tool. Two tests failed because of that, only on a busy computer, and only the first is proven to come from it. The builder had nothing to fix, but each failure counted against its limit. This is fixed on `main`.
5. **The question about a limit says too little.** "Stage `build` ran 3 times" looks the same whether the same mistake came back or each review found another one. A person needs to see what the last review said.
6. **One round of work asked twice.** The limit counts each stage, so after "continue" for `build`, `review` asked for itself a moment later.

## Run 3: what happened last, next to the question about a limit

From commit `c082c3c`. This time the factory also ran the checks of the page (`pnpm lint`, `pnpm typecheck` and `pnpm test`). The reviewer's prompt asked it to list everything at once, and to name the test for each point of the work item.

| Stage | Outcome | Time | Tokens in | Tokens out | All tokens |
| --- | --- | --- | --- | --- | --- |
| build | failed | 22 min 19 s | 451,679 | 33,051 | 14,656,238 |
| build | passed | 5 min 15 s | 181,007 | 860 | 819,248 |
| review | changes | 9 min 51 s | 204,486 | 4,578 | 1,433,500 |
| build | passed | 9 min 7 s | 69,222 | 12,252 | 9,779,443 |
| review | changes | 6 min 33 s | 185,612 | 1,881 | 846,380 |
| build | passed | 25 min 31 s | 547,170 | 39,398 | 20,755,556 |
| review | approved | 5 min 49 s | 90,438 | 4,966 | 982,609 |
| ship | accept | | | | |
| **All** | | **84 min 26 s** | **1,729,614** | **96,986** | **49,272,974** |

Three stages reported a cost, so the cost of the run is unknown.

**What went well**

- The checks of the page ran by themselves this time, and the page never broke. They sent the first build back, but only for the formatting of one line.
- The run stopped once at a limit instead of five times.
- The third build got eight points with an answer, and did all of them, each with a test.

**What went wrong**

1. **Two reviews missed the mistakes that mattered most.** The question showed the last visit of the wrong stage, so not the review that sent the work back. For a failed check, it cut off the end, which is where the error is. And an older run would have come to another next step after a restart. The reviews found missing tests, a wrong comment and wrong words.
2. **"Lists all problems at once" didn't happen.** The second review found missing browser tests that were already missing in the first.
3. **An unclear instruction became a mistake.** One of the eight points said to use one function for hidden characters and to keep line breaks. The builder did that for file names too, and changed the test that said otherwise. A file name could then have faked a line of the warning. This, the length of what is shown, and "1 more times" were corrected by hand after accepting.

## What follows

From the first run:

- The runner now sets the size of core dumps to zero for everything it starts.
- A prompt has only the name and size of a binary file. It also says that all new files become part of the result.
- The page shows the size of a binary file.
- While checking this, a browser test found another mistake: right after starting a run, the question before cancelling it could show its id instead of its title. Fixed.
- A warning next to the question says when the result has a binary file or a new file of more than 1 MB. It shows the name and size of each such file, in the page and in `lab show` (also with `--json`). A deleted binary file is no reason to warn.
- Open: the words in `lab show`, and showing the tokens that count for a limit.

From the second run:

- **A product's checks have to cover everything that a change can touch.** For Lab that is also `pnpm lint`, `pnpm typecheck` and `pnpm test`. The third run had them.
- Accepting still needs a person who reads the change. All checks and a review together missed wrong sizes and names.
- Done in the third run: a question about a limit shows what the last review or check said, and asks once for all stages of a round. See [0004](../decisions/0004-factories-in-yaml.md#limits).
- Open: a check that fails for another reason than the change shouldn't use up a visit. Lab can't know that by itself, but a person could say it.

From the third run:

- **A person has to read each result.** In all three runs, the checks and the reviews let something through that mattered: a core dump, a broken page, the wrong visit in a question.
- **What helped most was a list of what is wrong,** each point with its place in the code and what the right behaviour is, and the order to write a test first that fails.
- Open: would another model as the reviewer find more? Both workers used the same one. That is a question for the experiments of V2, and these three runs are its first cases.

## Repeat it

Run 1: "Let `lab run` start from an existing work item", with the behaviour of each case, from commit `8c71f74`.

Run 2: "Warn next to the question when the result has a large or binary file", with what counts as one and where it shows, from commit `69733ee`.

Run 3: "Show in the question about a limit what happened last, and ask once for each round of work", with what "continue" means for older runs, from commit `c082c3c`.
