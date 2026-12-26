# 26. What does OpenCode tell a client about its subagents?

24 December 2026 · OpenCode 2.6.6 over ACP, a fake model, Linux 6.18

## Question

A map of agents needs to know who started whom, and what each one is doing. Does an engine say that over ACP? And does Lab handle subagents correctly today?

## Setup

A small ACP client starts the real OpenCode with a temporary home folder and a model that follows a script. The model calls the tool `subagent`, and the subagent answers with text or runs a command. The client asked in three ways: without any option, with the capability `subagents` of ACP, and with OpenCode's own option.

## Result

| The client asks with | What arrives |
| --- | --- |
| Nothing | The subagent's **text, as messages of the main session.** Only `_meta["opencode/child-session"]` says that it isn't the main agent's. Its tool calls don't arrive. |
| `subagents: {}`, which is stable in ACP since November 2026 | The same as with nothing. OpenCode doesn't support it yet. |
| `_meta: { "opencode/child-session-updates": true }` | A notification `opencode/session/child_update` for everything that a subagent does, with its id, its parent, its depth and its title. States are `created`, `running` and `completed`. |

**Subagents work in the background.** The main agent's turn ended while a subagent still ran `sleep 3`. When that was done, the main agent went on by itself and wrote another message, without a new prompt.

**Tokens of subagents are missing.** The model answered four times with 15 tokens each, one of them for the subagent. The end of the turn said 45.

**So Lab makes three mistakes in a run whose agent uses subagents:**

1. It can take a subagent's last words for the agent's, also a line such as `Outcome: approved`.
2. It takes the end of the turn for the end of the work. Then it runs the checks and ends the engine, while a subagent may still be changing files.
3. A limit on tokens counts too little.

None of Lab's real runs so far used a subagent.

## Second round, for the repair

The same setup, with the option on. The model could wait before it answers, and each agent had a script of its own.

| Tried | What happened |
| --- | --- |
| One subagent, and a main agent that thinks for 1.5 s before its last message | **Total silence** between `completed` and the first word. Nothing comes after the last word either. |
| Two at once | One report to the main agent for each, or one for both. It goes on by itself each time. |
| Three levels | The one in the middle is `completed` **before** the one below it, then `running` again, then `completed` again. The main agent hears of it twice. |
| The model of a subagent fails | `failed`, with the error. The main agent goes on. |
| A subagent asks for permission | An ordinary `session/request_permission`, with the id of the **main** session. Only `_meta` and the id of the tool call say whose it is. |
| "Allow once" | The subagent goes on |
| "Reject" | The tool call fails and the subagent is `interrupted`. The main agent's turn isn't cancelled, unlike with a request of its own. |
| `session/cancel` during the turn | The turn is `cancelled`. **The subagents go on**, and the main agent after them. |
| `session/cancel` after the turn | Nothing |
| A subagent from before the session was loaded gets more work | **Nothing arrives about it**, and not even the main agent's next message. Only the result of the tool call says that it runs. |
| Tokens and cost | Tokens of the turn leave out the subagents. Cost includes them, but only until the end of the turn. Nothing comes afterwards. |

### Who says that everything is done?

Nobody. OpenCode doesn't, and ACP has no signal for it: its page says that the end of a turn doesn't mean that the children stopped, and that the parent may go on by itself.

But OpenCode can be asked. It offers `_session/steering`, which adds something to a turn that is going on. An image without content is never added, and the answer shows whether the session works:

| The session | Answer to an empty image |
| --- | --- |
| Does nothing | `promptRequired`, with the reason `noRunningTurn` |
| Works | An error about the field `prompt` |

Asked every 5 to 10 ms, in cases with one subagent, two, nested ones, one that failed, and one that was allowed or rejected:

- The main agent counted as working at the latest when the `completed` of its subagent arrived, also while its model was silent.
- It stopped counting within milliseconds after its last word.
- We never saw a gap in which nobody worked although something was still to come.
- For a subagent from before the session was loaded, it works after `session/resume` with that subagent's id.

### What didn't work

- **Waiting for silence.** A model that thinks looks the same as an agent that is done.
- **Waiting for `completed` of all subagents.** The main agent's last message comes after it, and a nested one is `completed` too early.
- **Waiting for one message after each `completed`.** Two reports can lead to one message or to two.

## What follows

- The runner asks for these updates, records them with the agent they belong to, and waits until all agents are done. That is the first part of [step 23](../plans/wave-4-the-working-day.md#step-23-agents).
- The map gets its tree from the engine, and never guesses it. See [0081](../decisions/0081-every-way-of-working.md#one-map-as-a-tool-of-its-own).
- Lab reads both forms: OpenCode's own now, and the one of ACP for engines that have it.
- After a turn with subagents, the runner asks OpenCode until nobody works. See [0007](../decisions/0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more).
- Tokens and cost of such a turn are "or more".

**Not tested:** a real model, an engine that uses ACP's form, more than three levels or four subagents, a slow computer, and other versions of OpenCode. A command that the shell of OpenCode runs in the background can also outlive the turn. Lab doesn't wait for it.

## Repeat it

`cargo test -p lab-runner --test runner opencodes` runs the real OpenCode with the fake model: the three mistakes, three levels with a request and a failure, and a loaded session. The client that asked every few milliseconds isn't in the repository.
