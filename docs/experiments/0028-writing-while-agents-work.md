# 28. What happens to a message, a request and "Stop" while agents work?

24 December 2026 · OpenCode 2.6.6 over ACP, a fake model, Linux 6.18 · For step 13 of the [plan](../plans/wave-4-the-working-day.md#step-13-conversation)

## Question

[0061](../decisions/0061-a-conversation.md) left open what a message does while the main agent goes on by itself, and whether deleting a session deletes those below it. And what exactly is in a request for permission and in a form, so that Lab can compare and show them?

## Setup

As in [experiment 26](0026-what-opencode-says-about-subagents.md): a small ACP client, the real OpenCode with a temporary home folder, and a model that follows a script and can wait before it answers. Each OpenCode ended because its stdin was closed.

## Result

**A message in these moments:**

| When it is sent | What happened |
| --- | --- |
| Only a subagent works | An ordinary turn. The subagent goes on, and the main agent hears of its end later. |
| The main agent goes on by itself, and its model thinks | OpenCode lets it finish first, then answers. **The main agent's own words never arrive at the client.** |
| The same, in the middle of its text | The rest of that text never arrives |
| The same, while it runs a command | Both become one. The model gets the message together with the result of the command, and answers once. |
| Nothing works | An ordinary turn |

The words aren't lost in OpenCode: `session/load` repeats them.

**"Stop":**

| When | What happened |
| --- | --- |
| `session/cancel` while the main agent goes on by itself | Nothing. It goes on. |
| `session/cancel` while a request for permission or a form is open | The turn ends as `cancelled`. OpenCode takes its request back with `$/cancel_request`. |

**Deleting:** `session/delete` for the main session also deleted the three sessions of its subagents. No table with messages had anything left. What stays is a counter, the project, and a folder `snapshot` with OpenCode's own copy of the files.

**Requests for permission:**

| | |
| --- | --- |
| The tool | In `toolCall.name`, such as `shell`, `edit` or `write`. The last two have the same `kind`, `edit`. |
| A command | `rawInput` has `command`, `description`, and the folder as `cwd`, or as `workdir` if the model chose one. Also `timeout`. |
| A file | The full path in `locations`. `rawInput.path` can be relative, as the model wrote it. |
| Something outside the folder | **Asks twice** if both the folder and the tool have to be asked for. Both requests have the same tool, input and id. The first one lacks the change to the file. |
| Two commands at once | Two requests, and both are open |
| From a subagent | `sessionId` is the main session. `toolCall._meta["opencode/child-session"]` has the subagent's id, and the id of the call starts with it. |

**Forms:** `elicitation/create` with a list to choose from (`oneOf`, or an array with `anyOf`) and a second text field for each question, for another answer. Nothing is `required`. **"Decline" and "cancel" both end the turn as `cancelled`,** and the model isn't asked again. Subagents don't have the tool.

**A model that fails** gives an error as the answer to the prompt. The engine and the session go on.

## What follows

- **A message waits while the main agent goes on by itself,** as it waits for a turn. Lab asks OpenCode right before it sends one. Between the end of a subagent and the moment in which the main agent begins, OpenCode says that nothing works, and a message in that gap lost its words too. So after such an end, Lab gives the main agent up to 5 seconds to begin.
- "Stop" outside a turn has to end the engine.
- Deleting the main session is enough. See [0061](../decisions/0061-a-conversation.md).
- Lab can compare the tool, the input and the paths of a request as they come. "Allow in this conversation" also answers the second of two equal requests, and "Allow once" doesn't.
- 0055 said that the turn goes on after "Skip". With OpenCode, it doesn't.

## Not tested

- A real model, and other versions of OpenCode.
- Whether the gap can be longer than 5 seconds.
- Whether the merged answer in the third case can be told from the main agent's own words. The client can't see it.

## Repeat it

`cargo test -p lab-runner --test runner opencode` has a message while the main agent goes on by itself, "Stop" while a subagent works, permissions and a form. The client that tried the rest was a throw-away script.
