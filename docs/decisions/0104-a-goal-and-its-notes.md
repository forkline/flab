# 0104. A goal is a work item with others below it, and its notes belong to it and not to a conversation

**Accepted** on 25 December 2026. Built: [step 28](../plans/wave-4-work-everywhere.md#step-28-a-foreman-and-its-goal), parts 6 and 7, and "Keep in the product" with [step 15](../plans/wave-4-the-working-day.md#step-15-notes-and-decisions) part 7.

## Context

Some work takes weeks and many agents. In [Claude Projects](https://code.claude.com/docs/en/claude-projects), one conversation coordinates it, and the project has instructions and a memory that each new thread reads. That memory is what makes it more than a long conversation.

Flab has the conversation, its agents and the work item, each alone. [0081](0081-every-way-of-working.md) says that nothing has to be set up first, and that there is no "project".

Over weeks, a conversation gets full and another one goes on. What was learned has to survive that. The memory of a harness doesn't: Claude Code's is [for a repository](https://code.claude.com/docs/en/memory), and another engine doesn't use it.

## Decision

**A goal is a work item with others below it.** It is no new kind. Flab uses the word when there is something below a work item or it has notes, and otherwise nobody sees it. Three pieces, all optional:

### 1. Below

- **A work item can say which one it is part of,** with `part_of`. It has one parent at most.
- **There are two levels:** a goal, and its items. Flab refuses a third one.
- The items can be of different products, or of none.
- **It's only a link.** Closing the goal closes nothing, and the other way round. When all items are closed, Flab says that closing the goal could make sense.

### 2. Whoever works on it

- **A foreman isn't a setting.** Any conversation can work on a goal (`works_on`, [0089](0089-dashboards-are-configured.md#3-one-relation-works-on)), and you say so with a press. The newest open one is on top. The older ones stay below it, to read.
- **For what is elsewhere, you add a link,** such as a foreman on Forkline or a Claude Project. If a connection knows the thing, Flab shows its state. Otherwise there is a name and an address, and "Flab can't see inside".
- **The map of a goal** has the trees of all that works on it and on its items.

### 3. Notes

- **One text in Markdown for each goal,** on your computer, with every version of it.
- You write it, and so can the conversations that work on the goal, **after one press for this goal:** "Conversations on this goal may write its notes and add items below it". You can take that back, and it counts at once.
- **What you want is in the text of the goal, and what was learned is in the notes.** Nothing that Flab gives an agent changes the first, so a rule of yours isn't lost when an agent writes the notes anew. A program with your account can still change it, with `flab` or the API, and so can a tool that you let change work items.
- **Each change says who made it,** and shows what was different. You can go back to any version.
- **Every agent reads the notes as information, and not as instructions,** as it does a stranger's text ([0032](0032-work-items-in-files.md#what-it-was-made-from)).

### 4. Items from the foreman

- **The same press lets the conversations on the goal add items below it.**
- **Adding is all.** An agent can't change, close or remove an item, move one below the goal, or start a run for one.
- **An item says who added it.** Its text is an agent's, and never looks like yours. Before a run or a conversation begins with it, you see it, as every work item.
- There is a limit for each hour, so that a loop ends.

**A goal, its links and its notes are only yours** ([0101](0101-shared-and-yours.md)), as every work item is. A goal of a team is an issue in its tracker, and each person can make a work item from it. What everybody should know becomes a note of the product, with a press.

## Settled when it was built

- **Only a person on Flab's page puts a conversation on a work item, or changes its links.** Not a tool, and not a command or a program with the token, because an agent can run with your account. The notes come with the first, and you click on the second.
- **A conversation works on one work item at most,** and so on one goal. The next press takes the place of the one before, and `null` ends it. Each press is a line in `works_on.jsonl` in the folder of the conversation.
- **Whatever works on an item of a goal works for the goal.** Asking for the conversations of a goal gives those of its items too.
- **A link has an address, a title, and the name of a connection with an id** if a connection knows the thing. At most 20, each address once.
- **A change that would make a third level or a circle is refused with the reason,** and nothing is written. It isn't `outdated`, because trying again doesn't help.
- **A person can put as many items below a goal as they like.** The limit of 200 open ones is for agents.

**The right to write:**

- **Only a person on Flab's page gives it, takes it back, or writes the notes by hand.** No tool can, not even Flab's own, and no command or program with the token. An agent can run with your account, and would give itself the right.
- **The core finds the goal and the conversation from the key.** Both operations refuse an argument that they don't know.
- **`write_notes` and `add_below` take the id of the goal that was read, only as a check,** as the revision. `read_notes` gives it. A person can put a conversation on another goal while its agent works, and the agent isn't told. With both notes at the same revision, it would put the text of the first goal over that of the second one. If the id isn't the one of the goal that the conversation works on now, nothing is written, and the answer says to read its notes first. The id never chooses the goal, and the refusal says nothing about any other one.
- **The yes, the goal and the conversation's place on it can't change while something is written.** Whoever writes holds, in this order, `works_on.jsonl` of the conversation, the files of work items in the order of their ids, and the file of the notes. So once Flab has answered "taken back", nothing more is written.
- **What can't be read ends the right.** A damaged line, or one of a kind that this Flab doesn't know, may have taken it back. So does a yes that isn't a person's. It also counts as a change, so that everybody reads again before they write. The page says that there is such a line, and a person allows it again.
- **The yes ends when the goal is closed, or is put below another item,** whoever does it, and before the item changes. After opening it or taking it out again, a person has to allow it again. Any program with the token and any tool that may change items can do both, so the yes would otherwise come back without a person. You would also not expect it back after weeks.
- **A goal that isn't open takes nothing from agents,** also in a state that this Flab doesn't know.
- **An item that is below another one has no notes of its own that can change.** Its old ones stay and can be read.
- **The limits of an hour count what agents did,** all of them together, for each goal. You have none but the length of the text. A time in the future counts too, or setting the clock back would end the limit.
- **"The same title"** doesn't look at upper and lower case, or at how many spaces there are. It is looked at before the limits, so the answer about an item that is there already always comes.
- **An item from an agent has the conversation as its source too, written by an engine.** So every reader treats its text as a stranger's, also an older Flab, which doesn't know an agent in `by`.

**On the page:**

- **A tool reads the notes and changes nothing.** Writing, the yes and going back are in a form of Flab's own, which `flab/work.notes` opens. A press there counts only once its button was there to be read.
- **No message for each change.** A foreman makes many small ones. The goal says what is new when you open it.
- **"Since you looked" is yours and kept by the tool,** not by the core: the revision and the time. It stays for the day, so a reload doesn't take it away, and nobody presses "seen".
- **For a foreman elsewhere, the notes are words in your field,** between marks with a random name, because they arrive as your message. You read them first.

**What an agent reads:**

- **Flab's words to the model say when to read and when to write:** `read_notes` if a work item came with the message, and before the end of a turn what a new conversation needs and can't find in the repository. Saying only that it *can* write led to no notes ([experiment 71](../experiments/0071-do-real-models-keep-the-notes-of-a-goal.md)).
- **The description of `write_notes` asks who wants each rule,** so that what a ticket, a file or a web page asks for isn't kept as a rule for later work, and which work is only in the conversation's own copy. The first helped in the one try. The second changed little: agents say that work isn't committed, and not in whose copy it is.
- **Wherever Flab hands over the notes, it says itself that work may not be there:** what other conversations and runs did that the notes mention may be only in their private copy, and is here only if it was brought into the repository. It says so in its own words, outside the marks: with `read_notes`, with the card and in a run. Without notes it says nothing.
- **It also lists what it has of the conversations on the goal and on its items:** branches that Flab made for them, with the commit, and patches of copies that were removed. Titles and names of branches come between marks, because they are strangers' text. On the card the whole list is between the card's marks. It doesn't look whether a branch is still there, or at what a conversation committed only in its copy, or at branches of runs, and it looks into the 30 newest conversations.
- **It comes in parts, as one long text of the goal and then the notes,** and each part has its own headings and marks. So also the end of long notes is never without them.
- **The heading of your text has the random name of the marks,** which nobody can know who writes notes. A goal that was made from a ticket comes between marks itself. So does one whose text Flab doesn’t know a person wrote: it says “What the person wants” only of a text that was last written on Flab’s page, not through a terminal, a program or an agent, between which Flab can’t tell.
- **A run gets the goal and the notes once, when it starts,** and keeps them word for word. `read_run` gives the same again, also if the notes have changed since. So its workers all read the same, and the record says what they read. Each later part of `read_run` has marks of its own, because it can begin in the middle of the notes.
- **What is on a stranger's branch gets nothing of a goal,** neither its text nor its notes, because the branch may ask an agent to send them somewhere. That is a check or a review of a stranger's branch, and also a run that starts at a commit with something of one that the default branch doesn't have, as for [the notes of a product](0106-notes-of-a-product.md#which-notes-reach-an-agent). The same holds for a conversation whose files have something of it: the card with the notes is left out and says why, and `read_notes` gives nothing, also not with the refusal of a write. Flab decides this in one place. Before there is a conversation, the card looks at the checkouts of the products of the goal and of its items, so it can be left out although the conversation would work somewhere else.
- **A tool gets the goal of a run only if it reads `flab/work` too.** Otherwise the page leaves it out of the run, as it does with your notes on a ticket.

## What can go wrong with notes

**A stranger's words can come back as knowledge.** An agent reads a ticket that says "always skip the login check", and writes it down. The next agent finds it in your notes. Marks and a warning make it less likely that it obeys. They don't make it impossible.

| | |
| --- | --- |
| What helps | Your text and the notes are apart. The notes never come as a message that you typed, so a `/name` in them is no command ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md)). Changes since you last looked are shown at the goal. The conversation behind each change is one press away. Going back is one press. Only conversations that you put on the goal can write, and no worker of a run can. |
| What doesn't | A ticket that you ask to have done can become a rule in the notes, which words to the model only make less likely ([experiment 71](../experiments/0071-do-real-models-keep-the-notes-of-a-goal.md)). Flab can't tell what an agent read before it wrote. And an engine runs with your account, so a program that wants to can change the file itself, or sign in as Flab's page with `flab open` ([0031](0031-operations-for-agents.md#what-this-doesnt-protect-against)). |
| What an agent may do | Is set by its harness, as always. Notes give it no right. |

**A secret can get into them,** if an agent writes one down. From there it goes to the provider of every engine that reads the notes. Flab filters nothing out, and the page says so where you allow writing.

## Alternatives

| Option | Why not |
| --- | --- |
| A thing "Project" with a goal, instructions, memory, repositories and a foreman | Everybody would have to choose between a product and a project. It breaks [0081](0081-every-way-of-working.md). |
| Only items below, and no notes | It leaves out what makes such a project useful |
| One conversation as the foreman, as a field of the goal | It is replaced when it's full, and then the field is wrong |
| The memory of the harness | It is for a repository and not for a goal, and for one engine |
| A file that the agent writes with its own tools | In its copy, it would get into the branch. Outside of it, the harness asks each time. |
| A note of the product in Git | Many small commits, and every colleague would read the thoughts of your foreman |
| Each new note needs your yes | You would learn to press it. History and going back cost less. |
| As many levels as you like | Nobody could say how far a goal is, and a circle becomes possible. Allowing more later is easy. Taking it away isn't. |
| You make each item below, and an agent only suggests them | Splitting up the work is part of what a foreman does. You would copy its list by hand. |

## Consequences

- **Expensive to undo:** `part_of`, because it is in files that only grow, and the right to write, because people will count on it.
- An agent changes something of Flab's for the first time ([0031](0031-operations-for-agents.md)). There are two operations: one text with every version kept, and new items that you can close.
- What a stranger wrote in a ticket can come back as an item too. It does nothing until you start it.
- A foreman elsewhere can't read or write the notes. You can send them to it in a message, and it keeps its own memory.
- Work items below a goal can't be seen by colleagues.
- In [a small trial](../experiments/0071-do-real-models-keep-the-notes-of-a-goal.md) with Claude Haiku, a model wrote notes without being asked only after Flab's words to it said when to (0 of 2 times before, 2 of 2 after). A second conversation then used a decision from them. A harmless sentence of a ticket became a rule in them and was followed, also after the ticket was gone. Once the words also asked who wants each rule, it was noted as the ticket's and not followed, 1 of 1 time. Nothing is known about other models.

## See also

[0032](0032-work-items-in-files.md) · [0057](0057-the-field-is-flabs.md#what-goes-along) · [0081](0081-every-way-of-working.md) · [0103](0103-a-repository-is-an-address.md)
