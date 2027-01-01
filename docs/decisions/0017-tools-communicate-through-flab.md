# 0017. Tools work together only through Flab: selection, shared data, actions and events

**Accepted** on 23 December 2026. What a tool may read without saying so, and following something that grows, came on 24 December 2026, and [a preview speaks to nobody](#a-preview-speaks-to-nobody) on 28 December 2026. Following a run isn't built yet ([step 17](../plans/wave-4-the-working-day.md#step-17-runs-and-factories)), and neither is an action for an agent ([step 11](../plans/wave-3-extensions.md#step-11-operations-for-agents)).

## Context

Tools from different authors have to work together without knowing about each other, and any of them can be removed. So a tool must be able to say "there is a kind of thing called a migration", "this can be done to it" and "this happened to it". Other tools use those names, or don't, and neither must break when the other is missing.

- **Whoever writes an action decides what it does,** and whoever writes another tool can ask for it. The person has to understand both.
- **A tool shows things that change while it's open,** but it must not learn about things that it didn't ask for.
- **A browser allows only about six connections to one address,** and Flab can be open in many tabs.
- **Reading again is too slow for something that grows.** The core looks for changes every 200 ms. For an answer that arrives in 250 pieces a second, that means late text, and the whole conversation again each time.
- **Naming a kind twice didn't work.** A tool with code had to name a kind in `inputs` or `writes`, and again in `reads`. In the first trial with a real model, three of eight tools had code. Two of them followed something, and both failed because of this, although the guide had said it ([experiment 23](../experiments/0023-asking-an-agent-for-a-tool.md)). So the rule was the problem, and not the reader.

## Decision

Tools never call each other. The fields and calls are in [Extending Flab](../extensions.md#how-tools-work-together) and in [Flab UI](../../ui/README.md#what-a-tool-can-do).

### Four ways, all through Flab

1. **Selection.** A tool publishes what is selected, and others can follow it. Following is your choice, and a pinned view never moves.
2. **Shared data.** Tools read and write kinds in the shared model.
3. **Actions.** An extension adds a verb to a kind, such as "Restart" for pods. It appears wherever that kind is shown.
4. **Events.** A tool says what happened to a thing, and each tool that listens hears it. Nothing starts from an event yet.

### When something a tool has read is different, its `watch` runs again

- **A tool hears "read it again", and nothing else.** The message doesn't say what changed. The tool reads what it needs and shows it. It is told once, until it reads again.
- **The shell knows what each tool has read,** and tells only the tools whose answer is different now. So a run that moves on doesn't disturb a tool that shows another run, and an event without a visible change disturbs nobody.
- **One stream of events for all tabs of the page.**

### A tool adds kinds, actions and events under a name with an owner

**Every name has an owner in front:** `acme/migration`, `acme/migration.undo`, `acme/migration.finished`. The author chooses the word. `flab/` is for Flab alone, and a tool never writes Flab's own kinds.

- **Anybody can use a kind of anybody.** The owner in front prevents accidents. It isn't a permission, because Flab can't check who owns a word.
- **A kind doesn't need a description.** If no tool here describes it, Flab shows its name, its id and a plain table. A name that nobody describes is no mistake, because the tool that does may not be installed.
- **If two tools describe the same name differently, the first tool by name counts,** and Flab says so in the list. It doesn't depend on which was installed or built first.
- **An action on something of Flab's** has the owner's name, and says which kind it is on.
- **An action appears wherever its kind does:** in the menu of a panel, in the list of shared things, and among the commands.

### When Flab asks before an action

| Who wants it | Without `confirm` | With `confirm: true` |
| --- | --- | --- |
| You, with Flab's own button | No question | Asks |
| The tool that brings the action | No question | Asks |
| Another tool | Asks | Asks |
| A program with Flab's token | No question | Refused. Nobody is there to ask. |
| An agent in a run | Refused, as everything that changes something ([0031](0031-operations-for-agents.md)) | Refused |

- Another tool's request is a surprise to whoever wrote the action, so a person looks at it.
- **A tool can only ask while it has the keyboard** ([0014](0014-isolated-tools.md)). So no action starts in the background.
- **The question is in Flab's words:** the title, the thing, the values, which tool asks and which one does it.
- **The page knows which tool asks, and the core doesn't** ([0027](0027-signing-in-a-page.md)). The page compares each message with the tool's file. The core does the same again with the name that the page claims, and refuses `confirm` without a word from the page that somebody agreed. That catches our own mistakes. It can't catch a page that lies.

### What an action does is a named command

It is a command of the tool that brings it ([0016](0016-named-commands.md)). `flab check` says so if the action names one that isn't there.

- **The command gets what it names:** fields of the record, its `id`, and everything that the asking tool added. A tool can't replace a value that the record has, and can't add one that the command doesn't know.
- **Agreeing to an action doesn't allow the tool that has its command.** That is a question of its own, [once for each tool](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands). Until then nothing runs and nothing is written down. Then Flab asks for the action again by itself.
- **That question opens at once,** and not as a line in a panel, because an action always begins with a person who presses something. The tool that asks counts against the two questions in three seconds.
- **The command runs in the name of the tool that has it,** whoever asked. The journal says who did.

### A preview speaks to nobody

**Accepted on 28 December 2026.** What an agent made and you didn't keep [opens without a press](0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything), so none of the four ways leads out of it by itself: what it publishes and its events reach only itself, an action becomes a line that says what would happen, and a selection reaches others only after a press in the preview, and never a tool with commands or a conversation. What it reads and follows is as in a tool that you kept.

### A tool may read what it follows and what it saves

- **A tool with code may read every kind in its `inputs` and `writes`.** `reads` is for the other kinds. What isn't in one of the three is refused.
- **The person sees the same as before.** Flab adds these kinds to what the tool reads. So they are in the list that you see before the code of an agent runs, and in the Tools workspace.
- A panel doesn't change. It reads only what its query says.

### A tool can follow something that grows, and gets only what is new

- **Two calls in the library, for every tool.** One reads a page of what is there, and the other gives everything after that, in order. Nothing is missing between the two, and nothing comes twice.
- **A busy agent in the background costs nothing until somebody looks at it.** Both calls give the main agent's entries, and one entry for each other agent, which can be asked for.
- **It works for kinds that grow.** That is `flab/conversation` now, and `flab/run` in step 17. For others it is refused.
- **Nothing piles up.** The shell asks for the next parts only when the tool has taken the last ones, as with a command that follows. The core joins what came meanwhile. A slow tool gets larger parts and not more of them.
- **No connection for each conversation.** The page's one stream says that a conversation grew, and the page asks for what is new. The core looks only at the one file of a conversation that is working and that a page follows.

## Alternatives

| Option | Why not |
| --- | --- |
| **Working together** | |
| Tools send messages to each other | Every pair needs an agreement, and removing one breaks others. |
| One selection for the whole window | Views move without you asking for it. |
| Data-flow rules that follow data between tools | A research problem of its own, and it can't be enforced for native programs. |
| `requires`, a list of other extensions | Tools would depend on each other |
| **Hearing of changes** | |
| Pass the events on to tools | A tool would learn about things it never read, and each tool would have to work out what an event means for it |
| Send the new data by itself | The shell would have to guess which part the tool still wants. A tool that is busy or hidden would get data that it doesn't need. |
| A stream for each tool | The browser's limit is reached with a few tools or tabs |
| A `SharedWorker` for the stream | One more program to build and to debug, for what a lock and a channel do in a few lines |
| Read everything again every few seconds | Slow to notice, and work all the time |
| Tools listen to `flab/run.changed` too | `watch` already does that, and can't miss any |
| **Names, kinds and actions** | |
| The tool's name in front of the kind, given by Flab | Then only that tool could use it, and renaming a folder would lose its data |
| A kind without a description is refused | Removing the tool that describes it would break the others |
| A schema for each kind, checked on every write | It needs versions and migrations from people who write ten lines of YAML. The plain table shows whatever is there. |
| Write down the action, and then ask for its command | The journal would fill with actions that never began |
| An action is a message to the tool that brings it | The tool would have to be open, and nobody would see what it does |
| Ask before every action | People stop reading questions that come all the time |
| **What a tool may read** | |
| Say it more clearly in the guide | It was there, in the table that both agents had read |
| Let `flab check` find it in the code | A kind can be in a variable, so it would miss some. And everybody would still write each kind twice. |
| Read everything without asking | You couldn't see any more what a tool looks at |
| **Following what grows** | |
| Read everything again with each change | Slower with every message |
| A stream of its own for each open conversation | With two pages and a log, the browser's connections are used up |
| A WebSocket | A second kind of connection, with its own signing in and its own end |
| Look at everything every 25 ms | It reads all folders. One file costs nearly nothing. |
| The runner sends to the core directly | A second way for the same thing, which fails differently when the core restarts |
| Calls only for conversations | Then step 17 needs others |

## Consequences

- Removing a tool leaves a placeholder and never loses data.
- While you arrange a layout, Flab can draw these connections as lines.
- Pods, Logs and an incident timeline use all four ways, and each also works without the others ([experiment 19](../experiments/0019-tools-together.md)).
- **A tool that only watches and reads is live without any code for it.** A hidden tool is told too, and can wait until it's visible.
- A list is read again for each change to any of its things. That is cheap for a few hundred runs on your own computer. [Experiment 16](../experiments/0016-real-runs-in-the-page.md) has the numbers.
- Two authors can choose the same word by accident. Flab shows that, and one of them has to rename.
- **A tool can write nonsense into a record of another one.** Its history says who did, and nothing is overwritten.
- **Values can come from any tool that may write the kind.** So a command gets each as a part of one word, never as a part of a line that a shell reads.
- An action whose command needs more than the record has works only for a tool that adds it. From Flab's own button it's refused, with the name of what is missing.
- An agent can use an action as soon as step 11 has a way to ask a person.
- A tool that follows runs without reading them says that it reads them. That is rare, and the list is then too long and never too short.
- What a tool reads besides its inputs and what it saves can still be forgotten, and is only noticed when it runs.
- Text that is followed is up to 25 ms later than it could be. A person doesn't see that ([experiment 24](../experiments/0024-a-long-conversation-in-its-frame.md)).
- Following has to survive a new start of the core and a lost connection. The page then asks again from the last part that it has.
- A tool that reads a conversation gets its title, state, place and [agents](0061-a-conversation.md#decision), and not its entries, and hears when one of these changes. That is all that a map of the agents needs. For a tool of your own, the page [names each field that it gives](../extensions.md#what-read-gives-of-a-conversation), with `read` and in a list, so a new one stays out until somebody adds it. It gets no `wanted` or `came`, and only `yes` for `failed`. Of a message that waits, it says only that it is there. Of an open request, the agent has up to 300 characters of what it asks (`asks`), as it has its latest tool call (`doing`). `entries` shows both with the same right.

## See also

[Shared model](../model.md#tools-and-the-model) · [New kinds](../extensions.md#new-kinds) · [0003](0003-definitions-and-records.md), for shared things and the journal · [0035](0035-one-file-for-a-tool.md), for the file of a tool · [0015](0015-three-ways-to-make-a-tool.md), for what you see before an agent's tool opens
