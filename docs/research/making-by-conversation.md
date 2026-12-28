# Making things by talking with an agent

Read on 28 December 2026 · Led to the proposals in [0015](../decisions/0015-three-ways-to-make-a-tool.md#making-by-talking-live), [0055](../decisions/0055-where-a-conversation-works.md#only-flab) and [0099](../decisions/0099-a-workspace-is-a-file.md#with-an-agent)

Only what changed a choice. These products change every few weeks, so check a source before you rely on a detail.

## What it means for Flab

- **A conversation with the result beside it is the form that all of them came to.** None of the eight has a form with a "Start" button and a result page any more. Flab's run for "Ask an agent" is the odd one.
- **The agent looks at its own result before it says that it is done.** Claude Code and v0 do this inside the agent's turn. Lovable, Bolt and Claude's artifacts have a button, and Bolt warns about pressing it again and again. So the way without an end is the button that starts a new message, and not the look inside a turn.
- **An end is a small number, and then a person.** Claude Code stops after 3 refusals in a row or 20 in all.
- **Fewer questions come from fewer abilities, not from a better question.** What asks least takes away tools or puts them in a box. A model that judges each step is called no security boundary by the ones who offer it.
- **What changes in place needs a mark, a way back for each step, and one place where it is kept.** Grafana came to all three within a year.
- **A press on the thing beats a description of it.** Cursor, Lovable, v0 and Figma Make all have it.

## The agent sees what it made

| | What happens when the result fails | Who starts it |
| --- | --- | --- |
| [Claude Code, desktop](https://code.claude.com/docs/en/desktop#preview-your-app) | After an edit it takes a picture, looks for errors and repairs them before it ends its answer. On unless you turn it off. | The agent, in its turn |
| [v0](https://v0.app/docs/llms.txt) | Repairs errors as part of making, and has "Fix with v0" for the rest | Both |
| [Lovable](https://docs.lovable.dev/features/preview-toolbar) | "Try to fix", a request of its own | A person |
| [Bolt](https://support.bolt.new) | "Attempt fix". Its help says not to press it over and over, and to go back to an earlier version instead. | A person |
| [Claude artifacts](https://support.claude.com/en/articles/9487310) | "Try fixing with Claude" puts the error into a message, which the person sends | A person |

**What we took:** the look inside the turn, for what Flab can say in its own words, and the button for the rest, as Flab has it now.

## Fewer questions

| | What it does | What it says about itself |
| --- | --- | --- |
| [Claude Code, permission modes](https://code.claude.com/docs/en/permission-modes) | "Auto" lets a second model judge each step. After 3 blocks in a row or 20 in a session, it asks the person again. | [The engineering post](https://anthropic.com/engineering/claude-code-auto-mode) also looks for instructions in what tools give back |
| [Claude Code, command line](https://code.claude.com/docs/en/cli-reference) | `--tools ""` takes all built-in tools away, and those of MCP servers stay. `--strict-mcp-config` leaves out every server that isn't named with it. | |
| [OpenCode, permissions](https://opencode.ai/docs/permissions) | `allow`, `ask` or `deny` for each action, also for the operations of a server. Denying `execute` lists those operations directly, instead of calling them from a script. | "Always" is remembered as a beginning of a command |
| [Cursor, run modes](https://cursor.com/docs/agent/security/run-modes) | A list, then a sandbox, then a model that judges | The judging is "not a security boundary" |
| [Claude Code artifacts](https://code.claude.com/docs/en/artifacts) | A page that uses a connection or gives a download asks before it is published, and whoever opens it before the first use | |

**What we took:** a place where the agent has only Flab's operations. That needs no judge, and both engines can do it by their own settings, as their pages say. We didn't try it yet.

**What we didn't take:** a second model that judges. It would be one more thing that a ticket can talk into something, and Flab would have to explain why it said yes.

## Changing what is on the screen

- **Grafana's assistant** changes the dashboard that is open, in place, and nothing is kept until you save. ["Undo turn"](https://grafana.com/whats-new/2026-09-21-try-dashboard-changes-confidently-with-grafana-assistant-undo/) goes back to before the last request. It is only for the last one, only while the page is open, and it refuses if you changed something by hand since. [Its guide](https://grafana.com/docs/grafana-cloud/platform/grafana-assistant/guides/dashboarding) shows a dashboard that isn't kept with another background.
- **Retool** [writes a checkpoint of the whole app](https://retool.com/blog/how-we-built-ai-assisted-development) before any change, marks what changed, and lets a person look at each. It writes queries, and "you trigger the execution". In its forum, people complain that it moved parts that it was told to leave.

**What we took:** changes in place, marks, "Keep" for all. **What we do differently:** one undo for each step and not for a whole request, steps of the person in the same line instead of a refusal, and a way back after a reload.

## Pointing

- [Cursor's design mode](https://cursor.com/docs/agent/design-mode): press one or more parts, or draw around them, and write a note.
- [Lovable's toolbar](https://docs.lovable.dev/features/preview-toolbar): select parts and describe. It took the place of a separate panel for visual edits.
- [Figma Make](https://help.figma.com/hc/en-us/articles/31304485164695): a chat, a preview, and a press on what you mean.

**What we took:** "Point" in the field, for a panel and for a part of a tool, which becomes a card that you see and can remove. Never "what you looked at last".

## What we didn't read or try

- We read documentation, posts and help pages. We didn't use any of these products for this page.
- Nobody says how long it takes until something can be seen, so there is no number to compare with.
- Whether an engine gives out the input of an operation while the model still writes it: Claude Code's messages have a form for it, and whether a long text comes in pieces or at once has to be measured ([the plan](../plans/live-making.md#measure-first)).
