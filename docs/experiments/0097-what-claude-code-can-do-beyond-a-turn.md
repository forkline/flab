# 97. What can Claude Code do beyond a turn, and does it run without an account?

30 December 2026 · Claude Code 2.1.358, a scripted model, and one prompt with a real account, Linux · For [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)

## Question

Does `claude`, started as Flab's adapter starts it, run with an empty home folder and a model that we script? Does it take a message in a running turn, a fork, going back, images and effort? Can one subagent be stopped? What does it say about context, limits and compaction? And does `--resume` take a session that began in the terminal?

## Setup

- `claude -p` with the options of `crates/flab-claude`, and a small client written by hand.
- A small scripted server for `/v1/messages`. It isn't in the repository.
- Each program ran in a container of bubblewrap with a home folder and process space of its own.
- With a real account, only for the limits: one short prompt to Haiku and a second session without a prompt, in an empty folder, without tools and with `--no-session-persistence`.
- "Documented" means the pages of the [Agent SDK](https://code.claude.com/docs/en/agent-sdk/typescript), the [command line](https://code.claude.com/docs/en/cli-reference) and [file checkpointing](https://code.claude.com/docs/en/agent-sdk/file-checkpointing), read on the same day. They describe the SDK's functions. **The messages that these send are mostly not documented,** so the names of the requests below are observed, unless it says otherwise.

## Result

### Without an account

**It runs,** with an empty home folder, `ANTHROPIC_BASE_URL` set to the server and any text as `ANTHROPIC_API_KEY`. It asked for nothing and answered after 0.4 s. Without the key it says "Not logged in · Please run /login".

- It sends `POST /v1/messages?beta=true` as a stream, and `HEAD /api/hello` once. `/context` in full also asks `/v1/messages/count_tokens`.
- It still tried to reach `api.anthropic.com`. With `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` it didn't.
- With a made-up `CLAUDE_CODE_OAUTH_TOKEN` in place of the key, it takes itself for a subscription. So limits can be tested too.

### A message in a running turn

A second user message on stdin. With a `uuid` in it, Claude Code tells what becomes of it:

```json
{"type": "command_lifecycle", "command_uuid": "…", "state": "queued"}
```

then `started` and `completed`, or `cancelled`. Flab's adapter sends no `uuid` and skips these messages today.

| `priority` | While a command runs | |
| --- | --- | --- |
| None, or `next` | The command runs to its end. The model gets its result and the message together. One `result` for both. | Documented |
| `later` | A turn of its own afterwards, with its own `result` | Documented |
| `now` | The turn ends as `aborted_tools`, and the message gets the next one | Documented |
| `now` with `"origin": {"kind": "human"}` | After 4 s of a command of 12 s: the command moved to the background, and the model got the message at once, in the same turn. After 1.5 s of one of 3 s: as `now`, once the command had ended. | The first is documented, the second isn't |

- **While the model writes, a message becomes the next turn,** with a `result` of its own, also with `next`. `idle` comes only after both.
- `interrupt` answers `{"still_queued": ["…"]}`, and **the message still runs** after "Stop". With `cancel_queued: true` it is `cancelled`. Both are documented.
- `cancel_async_message` takes one back while it waits: `{"cancelled": true}`. Afterwards it says `false`.

### Fork, going back and the terminal

Each time with `--resume <id>`:

| Tried | What happened | |
| --- | --- | --- |
| `--fork-session` in **another folder** | A new session with the whole history, which works in the other folder. The first one is untouched. Also while the first is still open. | Documented, without the folder |
| With `--resume-session-at <message>` | Only what came up to that message, and with it. For an answer, the `uuid` of its `assistant` message. For a message of the person, the model gets that one together with the next. With `--session-id` the fork got the id that we chose. | For the SDK (`resumeSessionAt`). `--help` doesn't list it. |
| `--resume-session-at` without a fork | The same session goes on from there, and so does the next plain `--resume` | The same |
| An unknown message | It ends with "No message found with message.uuid of" | Observed |
| `rewind_conversation` in the running process | It took back the newest message. For an earlier one, after a restart: `stale_target`. | Not documented |
| **A session from the terminal** | `claude -p --resume <id>` went on with it, and a fork in another folder too | Documented the other way round |
| The same while the terminal still had it open | Both could write, and neither knew of the other. **Afterwards the message that had come over `-p` was missing from the session.** | Observed |

Nothing lists sessions: there is no request for it, and `claude agents --json` was empty after the terminal had ended. The SDK reads the files.

**Files:** with `CLAUDE_CODE_ENABLE_SDK_FILE_CHECKPOINTING=1` at the start, `rewind_files` with `user_message_id` puts files back, and with `dry_run` it only names them.

- It covers what `Write` and `Edit` changed. A file that only a shell command had made stayed. What a shell or a person wrote later into a file that `Edit` had changed was gone. Changes of subagents aren't covered. The documentation says so for the shell and subagents.
- The conversation doesn't change with it.
- In a fork in another folder it restored nothing, and left the first folder alone.

### Subagents

`stop_task` with the `task_id` of `task_started` stopped only that one, in the background and in the foreground: `task_notification` with `stopped`. Another one went on, and the main agent heard of it and went on. **An agent below the stopped one went on too.** An unknown id is also answered with `success`. The SDK's `stopTask` is documented.

`task_progress` has the tokens of a subagent so far (`usage.total_tokens`), which the adapter doesn't read.

### What it tells

| | What arrives | |
| --- | --- | --- |
| Images | An `image` block in the message reached the model, with a line about where Claude Code keeps a copy | Documented |
| Effort | `apply_flag_settings` with `{"effortLevel": "high"}` counted from the next request on. **An unknown level is answered with `success`, and nothing changes.** `get_settings` tells what is used. | The SDK's function is documented |
| Context | `get_context_usage` with `"detail": "summary"` gives `totalTokens`, `maxTokens` and `autoCompactThreshold`, without asking the model | Documented for the SDK |
| Tasks | By default there is no such tool with the current models. With `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`: `TaskCreate` and `TaskUpdate`, one task at a time. With `CLAUDE_CODE_ENABLE_TASKS=0` too: `TodoWrite`, with the whole list each time. | Documented |
| Commands | Each with `description` and `argumentHint`, in the answer to `initialize` | Documented |
| Compaction | `status: compacting`, then `compact_result`, and `compact_boundary` with `trigger` (`manual` or `auto`), `pre_tokens` and `post_tokens`. The summary comes as a user message. `/compact` works as a message. A failure gives `compact_error`. | Partly documented |
| Limits | See below | |

**The size of the context can be smaller than the model's:**

| Session | `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` | `get_context_usage` | Summarizes at |
| --- | --- | --- | --- |
| Scripted model, made-up key | Not set | 400,000, while `modelUsage.contextWindow` said 1,000,000 | 367,000 |
| Real account, Haiku, once | `1` | 400,000 | 367,000 |
| Real account, Haiku, once | Not set, as Flab starts it | 1,000,000 | 967,000 |

The adapter passes on `contextWindow` as `size`, and of all models that were used it takes the largest. So `size` can be too large, as it would have been in the first session. It could also be that of a subagent's model with a larger window, which we didn't try. We didn't see it with a real account started as Flab does. Nobody sees it today, because the runner keeps only the cost of `usage_update`. `get_context_usage` is the one to ask.

**Limits, with a real account:** a `rate_limit_event` came with an ordinary answer, with `status: allowed`. That was one prompt. With a scripted model and a made-up token it was the same, up to the limit:

```json
{"type": "rate_limit_event", "rate_limit_info": {
  "status": "rejected", "resetsAt": 1798650960, "rateLimitType": "five_hour",
  "unifiedWindows": {
    "five_hour": {"utilization": 1, "resetsAt": 1798650960, "status": "rejected"},
    "seven_day": {"utilization": 0.3, "resetsAt": 1798737360, "status": "allowed"}}}}
```

Before that, `status` was `allowed` in two answers of two, and `allowed_warning` when the server said that a threshold was passed. The turn then ended with "You've hit your 5-hour limit · resets …". `get_usage` tells the same without a prompt, but not with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`. With an API key there is no such event, only `api_retry` with `retry_delay_ms` or a failed turn. The event is documented, but not `unifiedWindows`.

**This differs from the documentation,** which says that the event is "emitted when the session encounters a rate limit" ([`SDKRateLimitEvent`](https://code.claude.com/docs/en/agent-sdk/typescript#sdkratelimitevent)). It lists `allowed` as a status too. So Flab may use an early event, and mustn't count on it.

**For another engine in the middle:** a message with `"shouldQuery": false` asked the model nothing, and went along with the next one. It gives a `result` of its own. Documented.

## What follows

The names are those of the parts in [the plan](../plans/workspace-and-harnesses.md#the-parts).

| Part | | Limit |
| --- | --- | --- |
| H3, one set of tests | Possible | The real `claude` can take part without an account, if a fake model speaks `/v1/messages`. **Today [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#decision) says that tests never use the real one.** That changes with H3, or this stays unused. |
| H5, context | Possible | From `get_context_usage`, not from `contextWindow`: the adapter's `size` can be too large |
| H5, tasks | Possible with a limit | Only with a variable that Flab sets, and that gives the model tools it lacks by default |
| H5, what a command does | Possible | It is there already |
| H7, "Summarized here" | Possible | |
| H7, limits | Possible | Only with a subscription. An event came before a limit too, which isn't documented. |
| H9, pictures | Possible | |
| H10, a message in the turn | Possible | While the model writes, it becomes the next turn. "Stop" needs `cancel_queued`. The adapter has to send a `uuid` and expect a second `result`. |
| H11, stopping one agent | Possible | Those below it have to be stopped too |
| H12, going on in a second conversation | Possible | From any message, and in a private copy. The option for a message isn't in `--help`. |
| H13 | Only about OpenCode | |
| W14, going back with the files | Possible with a limit | The conversation yes. Its files only as far as `Write` and `Edit` go, so Flab's own trees are better. |
| H14, another engine in the middle | Possible, as far as Claude Code goes | |

Continuing a session from the terminal is possible once the terminal has closed it. Flab has to be told the id, or read files that are internal.

What isn't documented can change with any version: `rewind_conversation`, `get_usage`, `cancel_async_message` and `--resume-session-at` on the command line. An unknown request is answered with `unsupported_request`, so the adapter can notice.

## Not tested

Whether a real model follows a message in the turn. A limit that was really reached. Compaction with a real model. Images above the size limit. Agents in Claude's cloud. Several forks that work at once. Other versions, macOS.

## Repeat it

Start `claude` with the options in `crates/flab-claude/src/lib.rs`, `ANTHROPIC_BASE_URL=http://127.0.0.1:<port>`, `ANTHROPIC_API_KEY=x` and a temporary `HOME`. The server has to answer with the [events of a stream](https://platform.claude.com/docs/en/build-with-claude/streaming) and with a tool call `Bash` for `sleep 12`. Send `{"type":"control_request","request_id":"1","request":{"subtype":"initialize"}}`, a message, and a second one while the command runs. For limits, set a made-up `CLAUDE_CODE_OAUTH_TOKEN` in place of the key, and answer with the headers `anthropic-ratelimit-unified-status`, `-reset`, `-representative-claim`, and `-5h-` and `-7d-` with `status`, `reset` and `utilization`.
