# Wave 2: a real run on screen

## Step 4. Join

**Result:** the run list and run viewer show real runs instead of sample data. **Done.** See decisions [33](../decisions/0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again) and [34](../decisions/0014-isolated-tools.md#the-shell-asks-before-a-tool-cancels-a-run-or-opens-a-link), and [experiment 16](../experiments/0016-real-runs-in-the-page.md).

| Part | What |
| --- | --- |
| Serving | `flab serve` serves the shell on `localhost` and each opened tool on `<random>.localhost`, with the same headers as `ui/shell/server/tools.ts` |
| One program | The built page is inside the `flab` program |
| Opening | `flab open` opens the browser with a link that works once, so the token never appears in the address |
| Reading | References become API calls. Kinds in `ui/tool/src/model.ts` match the core's. |
| Live | One stream of events for the page. The shell tells each tool when something it reads has changed. |
| Signing in | The link that works once gives the page a key of its own. The page keeps it in storage that belongs to its address and port, and reads events with `fetch`, because the browser's `EventSource` can't send the `Authorization` header. Not a cookie: browsers send one for `localhost` to every port, so any other local server would get it. |
| Missing in the API | A list of products, and evidence as `patch` or `log` instead of plain text, as the viewer expects |
| Reconnecting | Continues from the last event. If the core is gone, the page says so and keeps showing what it has. |
| Acting | Answer, cancel and resume, with the result shown where you clicked |

How signing in works is in [decision 27](../decisions/0027-signing-in-a-page.md).

What the interface had to know:

- Remove `#sign-in=<code>` from the address first, then `POST /api/sign-in` with `{"code"}`. Before anything else, ask with `POST /api/here` whether this is Flab, and send the pass that its answer gives, never the key ([decision 27](../decisions/0027-signing-in-a-page.md#before-the-page-sends-anything)). After a 401, ask again. If Flab doesn't know the key, say how to open Flab again.
- For an action, 200 is `done`, 409 is `refused` with the reason, and a lost connection is `unknown`.
- Evidence comes in parts: read on from `next` until it's missing.
- Share one stream of events between tabs, because browsers allow about six connections to one address.
- Show who asked: `started_by`, `cancelled_by`, `answers` and `resumed` in a run, and `operations` in a visit. When a tool asks for an action, send its name in the header `Flab-Claimed-Tool`. See [decision 27](../decisions/0027-signing-in-a-page.md#who-asked).
- A run carries its factory's stages, so that `stages` can draw the whole factory and not only the path taken.
- A tool can't open a link by itself. The shell needs a message for it, and shows the full address before it opens anything. `text` has `onLink` for this.
- Products send no events.
- In Firefox, warn that a tool can send data out. See [experiment 13](../experiments/0013-tools-in-firefox.md).
- For development, Vite passes `/api` on with Flab's own `Host` and `Origin`.

**Tests:** in the browser, against a real core with the fake engine, in `ui/tests/core`: a run from start to finish, an answer, a cancelled run, a core that restarts, a diff of 50,000 lines. The isolation tests also run against the Rust server.

**Also check:** Firefox. Write down what works and what isn't protected.

**Done when:** you start a run in a terminal, watch it in the browser and accept it there.

## Step 5. Current ACP

**Result:** the current release of `agent-client-protocol` instead of 1.3.0. **Done.** See [decision 25](../decisions/0012-record-before-acting.md#what-is-synced-to-the-device) and the [research](../research/acp.md#for-the-conversation-screen).

- The code that uses it is in `crates/flab-runner/src/engine.rs`, plus one import in `lib.rs`.
- Keep speaking protocol version 1.
- Read the pages that the [research](../research/acp.md) didn't cover: permissions, tool calls and terminals. The conversation needs them in step 13.
- In the same step: write events to the device at the moments that matter (a stage ended, a question, the result), and measure what it costs.

**Done when:** all runner tests pass unchanged, with the scripted agent and the real OpenCode.

## Step 6. First real task

**Result:** Flab changes itself.

1. Create a Flab repository with `products/flab` and `factories/feature`.
2. Pick a small task from this repository with a clear check.
3. Run `feature` (build, review, accept) with a real model. Set `tokens` as well as `cost`, because some providers report no cost.
   Check the engine's permission settings first: Flab rejects requests during a run by default, and in OpenCode a rejection ends the turn.
4. Follow it in the viewer, answer its question and accept it.
   Check whether the model finds `read_run` and `read_evidence` by itself. In OpenCode they are behind its tool `execute`.
5. Repeat with two more tasks. At least one should be sent back by the reviewer.

**Write down:** everything that was confusing, slow or missing, the prompts that worked, and time, tokens and cost for each run. This becomes an experiment record, and the runs become the first cases for V2.

**Done when:** a branch made by Flab passes `just lint` and `just test`, and a person merged it.

From here on we use Flab for its own small changes whenever it's good enough.
