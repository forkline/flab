# Many conversations, one after the other

Read on 28 December 2026 · Led to the proposal [The queue](../decisions/0019-today.md#the-queue-one-after-the-other)

Only what changed a choice.

## What it means for Flab

- **A list by state is what all of them have, and going on by itself is what they leave to the person.** The lists of agents show who waits. You go there, answer, go back, and look again. Only mail has the other half: answer, and the next one is there.
- **The order is a few states with names, never a score.**
- **What is put off comes back at a time or when something new happens,** whichever is first.
- **A question for permission isn't answered from a short view.** Claude Code lets you reply from its peek, and for a permission you have to go in. Flab's queue shows the whole question, so it can be answered there.
- **What you type has to say where it goes.** That is what people complain about most when an app has many agents.
- **Coming back costs time, and a cue helps.** So each one begins with your own words and what came since.

## Lists of agents

| | Groups | One at a time |
| --- | --- | --- |
| [Claude Code, agent view](https://code.claude.com/docs/en/agent-view) | Pinned and those that need you on top, then working and completed. A row has the state, the latest status or question, and its age. | `Space` peeks: the exact question, or the result, with a field to reply. The arrows peek at the neighbours. `Enter` goes in, `←` comes back. It doesn't go on by itself after a reply. |
| [Cursor](https://cursor.com/help/ai-features/multi-agent), from a search result | A list at the side, with pins | No. In [a report of September 2026](https://forum.cursor.com/t/cursor-agents-ui-unreliable-task-switching-ambiguous-message-submission-and-unclear-completion-alerts/170506), a person writes that it is hard to tell a draft from what was sent, that a press can leave another task open, and that the sound for "done" doesn't say which one, or whether it needs you. |
| [Codex](https://developers.openai.com/codex/app/automations), from a search result | "Triage" collects what automations found, all or unread. A run that found nothing is archived by itself. | No |
| [Graphite](https://graphite.com/docs/use-pr-inbox), from a search result | Six sections for pull requests: needs your review, approved, returned to you, merging, drafts, waiting for review. A person can change them. | No |

## One by one

- **[HEY, Focus & Reply](https://help.hey.com/article/764-focus-and-reply):** what you marked "Reply Later", and nothing else. You reply to "one after another without having to look back at your Imbox". What you replied to is out, what you didn't stays for the next time, and you can take one out.
- **[Linear, triage](https://linear.app/docs/triage):** one key each for accept, decline, duplicate and snooze. A snoozed one is back "at a time of your choosing, or when there's new activity on that issue: whichever comes first". The page doesn't say whether the next one opens by itself.
- **[Gmail](https://gmail.googleblog.com/2010/10/new-in-labs-auto-advance-to-next.html) and [Outlook](https://support.microsoft.com/office/email-auto-advance-setting-fb1d3df0-d84e-4853-b319-f18661d0508d)** can go on to the next message by themselves, as a setting (from a search result).

## Coming back

In [a study of cues for programmers who were interrupted](https://www.microsoft.com/en-us/research/publication/evaluating-cues-for-resuming-interrupted-programming-tasks/) (371 were asked, then two kinds of cues were tried), people with a cue that was made for them finished about twice as often as with their notes alone. They liked best the one that showed the pieces of code in the order of time. We read the abstract only.

**What we took:** the cue is what you wrote and what changed, in order, and not a summary by a model.

## What we didn't find

- Superhuman's way to go on to the next mail: its help pages that we found don't describe it.
- How Conductor says that a workspace needs you: we read parts of its documentation, and they don't say it.
- A number for how long a person needs to come back to a conversation with an agent. Often quoted minutes come from other work.
