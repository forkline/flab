# 67. Does Lab's adapter work with a real Claude Code?

25 December 2026 · Claude Code 2.1.358, `lab claude-acp` through `lab talk`, Linux · For [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)

## Question

Does what was built against a scripted program hold with the real one?

## Setup

Lab with its own temporary data folder and made-up repositories. A subscription sign-in, Haiku for every session and subagent, no bypass mode. `--setting-sources project,local` and `--strict-mcp-config` kept the person's settings, hooks and servers out. A small program between the adapter and `claude` added these options and kept what went over the streams. The tools that reach other sessions or the cloud were switched off (`--disallowedTools`). 26 model requests, about 0.6 million tokens, nearly all from the cache, $0.09 at list price.

## Result

| Tried | What happened |
| --- | --- |
| A turn | `result`, then `session_state_changed: idle`. |
| A turn with a subagent and a command in the background | The main agent's `result`, the subagent's work, a turn that Claude Code began by itself (`origin: task-notification`), then `idle`. **The command still ran at `idle`.** When it ended, Claude Code began one more turn by itself. Lab ended its turn at the first `idle` and recorded the later words. Since then, Lab says that the command runs. |
| Asking: once, in this conversation, No | All as built. After No the turn went on. |
| Mode | Shown from the start. A repository's `defaultMode: acceptEdits` counts under `-p`: a `Write` in the folder didn't ask. |
| `ExitPlanMode` | Its input was `{}`: the model had written no plan file. The request said that the plan is missing. Allowing it with `setMode` was taken, and Lab showed the new mode. |
| `EnterWorktree` | No message told the new folder in that turn, so the next request said `unknown`. The next turn's `init` had it. From a linked worktree, the new one is made under the main repository, **outside the folder that Lab gave the conversation**. Lab has since counted it before a removal. |
| Subagent | On the map with its command and its words. |
| Stop during a command | `interrupt` stopped the command. A command **in the background went on**, until the engine ended: then Claude Code stopped it. |
| Lab's key for `lab mcp` | In none of the session files, debug logs or temporary files of the trial. |
| A repository's `.mcp.json` with a server `lab` | Started without a question, and loaded next to Lab's, which has a name of its own for each session (`lab_` and part of its id). |
| `apiKeySource` with a subscription | `none`, so nothing said "paid by use". |
| `/name` of a repository's skill as the first word | It ran. |
| `init` | Lists tools that reach beyond the session: `ListAgents`, `SendMessage`, `RemoteTrigger`, `CronCreate`, `ScheduleWakeup`, `Workflow`, `PublishPlugin`, `PushNotification`, `ShareOnboardingGuide`, `mcp__claude-code-remote__list_events`. |

## What follows

Nothing had to change in the adapter. A scripted test holds that a question in a turn that Claude Code began by itself arrives. [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#limits) has the new limits.

### Again, after what a background command does was built

5 more requests. `background_tasks_changed` has `task_id`, `task_type` (`local_bash`) and `description`, and Lab said that the command runs. When it ended, the turn that Claude Code began was shown, and its tokens counted. "Stop" while another one ran ended the engine, and no process of the command was left.

## Not tested

A plan that was written to a file, `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR`, what stays after `SIGTERM` or a kill, the person's own settings and hooks, an API key, agents in Claude's cloud, a session begun in the interactive program.

## Repeat it

Name `lab claude-acp --claude <program>` as an engine, with a program that adds the options above and passes both streams through.
