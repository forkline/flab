# The conversation window

**Decided on 29 December 2026,** and built with the parts below. How it looks in each state is in [the prototype](../design/prototypes/conversation.html), in four themes, on a phone and beside a workspace. It takes its look from the prototypes of [making by talking](live-making.md).

**In each state one thing leads: the question if there is one, else what comes, else the field.** All else is quiet, behind one press, or not there.

The normal state is an agent that works by itself. So nothing on the screen is kept free for a question, nothing explains permissions, and nothing warns of what you chose ([walls before questions](../security.md#walls-before-questions)).

## What there is, and what became of it

| What was in sight | Now |
| --- | --- |
| Title in the bar and again above the messages | Once, in the bar |
| "Your turn · default · 30 tokens" under the title | Gone. That the field is free says it. |
| "It's your turn. No engine is running, and your next message starts it again." | Gone from the eye. A screen reader still hears whose turn it is. |
| "It works." | One line with what it does now, and a clock |
| "All conversations", with how many need you | The list beside it. On a phone an arrow. |
| "Add what is selected", always | A quiet "+" with the name of the thing, only if something is selected |
| Engine and model, with "Usual:" or "own" | The two names. Whose choice it is stands in the list. |
| "Stop", "Stop and send" and "Send" in one row | "Stop" and "Send", round. "Stop and send" is at the message that waits. |
| "Enter sends, and Shift+Enter starts a new line." | On "Send" and for a screen reader |
| "Works in a private copy of shop · Asks before changes · paid by use" | "In a private copy of shop". The rest is where the model is chosen. |
| "Next step" and "Place and permissions", as links | In "⋯" of the bar |
| The panel's own menu and "Close" | In "⋯" too |
| Each step in a box with "Done" | One line: a sign, what it did, and a quiet value such as "+22 −9" |
| Folded steps of a turn that has ended | One line for all, "Changed 2 files, ran 5 commands", which opens, and already while the turn works. What failed, what still works or asks, and what you answered stay in view ([0061](../decisions/0061-a-conversation.md#reading-what-it-did)). |
| A question that you answered: "Answered", in a box | One line: what was asked, quiet, and your answer after it |
| Code in an answer, in one colour | With [colours](../decisions/0061-a-conversation.md#colours-for-code) from the theme |
| A conversation that opened at its end | Where your last message begins, if its turn has ended and not all of it fits |
| A question: who asks, twice; what "Allow here" means; "More to read"; "Say what to do instead" | One line, the command, two or three buttons, and one line about the yes that lasts. The field is where you say what else to do. |
| Several questions, one below the other | One at a time, "1 of 3" |
| New conversation: a form with product, repository, three places, files, folders that go along, what the engine does, what it starts | The field, and two quiet choices below it: about what, and where |
| Work: an empty list of work items, the conversations, an empty work item | The conversation, and the list once there is one. Work items when there are some, one of them when you choose it. |

While an agent works, 21 things were in sight in the panel besides the messages, 9 of them to press. Now there are 9, and 5 to press.

## Taken away because it only warned or explained

- "My folder" in the colour of a warning, before and in a conversation
- that Flab can't take anything back there, and can't keep two conversations apart. Who else works there stands at the choice, as a fact.
- "Never asks", and any mark on a mode. Its name stands after the model. In a conversation that is there, the one that asks before changes is left out.
- "Claude Code starts 3 things of this repository" at the field. The list is where the place is chosen.
- what the engine asks about, how it differs from another one, and its version, in the form
- "Read it first." at words from a tool. That they are from the tool stays.
- "A model reads your answer, so don't enter passwords or keys."
- that a command gets only the number of a card
- "Nothing. What you allow in this conversation is listed here."
- what a yes for the whole conversation covers, as a paragraph, and how to take it back. The button names it, such as "Allow cargo test here", and one line above it has the whole rule ([0055](../decisions/0055-where-a-conversation-works.md#what-allow-here-is-for)).

**What stays has a reason:** it says that something didn't happen, or keeps an answer from being given by accident.

- not signed in, an engine that isn't there, a message that wasn't sent, a browser that keeps nothing, a command that the engine doesn't have
- "Allow" stays pale until the end of a long command was in view, and isn't there for what can't be shown
- a button counts half a second after it came or moved, and keys that were meant for a tool don't count ([0057](../decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared))
- how many of your files aren't committed, in the quiet line of a new conversation, because the agent would not see them

## The controls

| | Looks like | For |
| --- | --- | --- |
| **The main one** | Filled, one at most | What leads now: "Send", an answer, "Commit…" |
| **A button** | Quiet grey | The other answers, "Take back" |
| **A choice** | Words with a small arrow, no fill | Engine and model, product, place |
| **A sign** | An icon with a name and a tooltip | Back, "⋯", "Stop", "Send" |

Nothing underlined acts like a button. A question, a notice and the line of state each have one form.

## In parts

| Part | What | State |
| --- | --- | --- |
| 1 | The mode of an engine can be chosen | Built |
| 2 | The list of conversations as a tool of its own, and Work with it | Built |
| 3 | The messages and the steps | Built |
| 4 | The strip: state, field, questions, what waits | Built |
| 5 | A new conversation | Built |
| 6 | A conversation at a service in the same form | |

Part 6 can come after the next release. The others belong together.

Still open:

- **A conversation that can't send its message belongs under "Needs you".** Now it is under "Earlier", because only its own page knows that the message is held. The core has to say it in the list. It comes with [W1](workspace-and-harnesses.md).

## What changes in "Ask an agent"

[Its prototype](../design/prototypes/live-tools.html) has the same field and messages. Two things follow from here: a question of the engine there looks as it does here, and the line below the field isn't there, because the place is never chosen.
