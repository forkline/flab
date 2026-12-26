# Conversations in other tools

Read on 24 December 2026 · Led to [0055](../decisions/0055-where-a-conversation-works.md), [0055](../decisions/0055-where-a-conversation-works.md#three-answers-to-a-request) and [0061](../decisions/0061-a-conversation.md)

## What it means for Lab

- Working in a separate copy is common. What happens to files that aren't in Git differs, and it's what surprises people.
- `.worktreeinclude` is read by two tools already. Lab reads it too, instead of a file of its own.
- ACP can now list and delete sessions. Lab uses only the second, and only for its own.

## Where the work happens

| | Claude Code | Codex |
| --- | --- | --- |
| Starts from | The default branch on the server, `origin/HEAD`. A setting makes it your current commit. | The last commit of the branch you choose |
| Uncommitted changes | Not in the copy. It has only what Git tracks at that commit. | Applied to the copy, if you choose a branch that has some |
| Ignored files | Copied if `.worktreeinclude` names them | The same. It skips links and never overwrites a file. |
| Packages | You or the agent install them | A script for each new copy |
| Moving between copy and folder | You can enter and leave a copy in a session | "Handoff" moves a chat and its changes |
| Removing | Asks if there is work in it. Ignored files don't count. Copies of agents in the background are removed by age, if nothing is in them. | Keeps the last 15, and saves a snapshot before it removes one |
| Without Git | Needs a hook that you write | Not possible |

`.worktreeinclude` has the syntax of `.gitignore`. Only files that match **and** are ignored are copied.

Cursor has a file with commands that prepare a copy, such as installing packages. Its page has moved to another address since, and we didn't read it. This is from a search result.

## Permissions

Claude Code saves "don't ask again" for a command in your main folder. It then counts in all copies, and stays when the copy is gone. For OpenCode, see [ACP](acp.md#permissions).

## Sessions in ACP

| Method | What the page says | OpenCode 2.6.6 |
| --- | --- | --- |
| `session/load` | Optional. Repeats the whole history. | Has it |
| `session/resume` | Optional. Repeats nothing. | Has it |
| `session/list` | Optional. Id, folder, and maybe title and time. | Has it |
| `session/delete` | Optional. The session is gone from the list. An agent may keep its data. Deleting twice is fine. | Has it |
| `session/fork` | Only a proposal | Says that it has it |
| Agents below the main one, `subagent_update` | The client asks for it with `subagents`. Each agent has a session of its own. The parent's turn can end while one works, and the parent can go on without a new message. A client can't write to them, and can stop one only if it says so. | Doesn't send it. It has a form of its own. |
| Cancelling | The client must answer open requests with `cancelled` | See [ACP](acp.md#permissions) |
| Forms | Must not ask for passwords or keys. `accept`, `decline` and `cancel` are the answers. | See [ACP](acp.md#questions-from-the-agent) |

## Long pages

`content-visibility: auto` lets the browser skip what isn't near the visible part. MDN says that skipped text can still be found with `Ctrl+F`, selected, reached with the keyboard and read by a screen reader. All large browsers have it since September 2024. **In Chromium the last part wasn't true:** the text was missing from the accessibility tree. See [experiment 24](../experiments/0024-a-long-conversation-in-its-frame.md).

## Not read

The code of these tools, how their screens look, and how they behave with very long conversations.

## Sources

Claude Code [worktrees](https://code.claude.com/docs/en/worktrees) · Codex [worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees.md) · Cursor [worktrees](https://cursor.com/docs/configuration/worktrees), not opened · ACP [session setup](https://agentclientprotocol.com/protocol/v1/session-setup.md), [list](https://agentclientprotocol.com/protocol/v1/session-list.md), [delete](https://agentclientprotocol.com/protocol/v1/session-delete.md), [cancellation](https://agentclientprotocol.com/protocol/v1/cancellation.md), [questions](https://agentclientprotocol.com/protocol/v1/elicitation.md), [subagents](https://agentclientprotocol.com/protocol/v1/subagents.md) and [all pages](https://agentclientprotocol.com/llms.txt) · MDN [content-visibility](https://developer.mozilla.org/en-US/docs/Web/CSS/content-visibility)
