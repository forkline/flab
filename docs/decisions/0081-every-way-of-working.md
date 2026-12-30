# 0081. Flab supports every way of working with agents, prescribes none, and shows all agents on one map, wherever they run

**Accepted** on 24 December 2026. The map, and seeing and talking to agents elsewhere, are built. Not built: runners elsewhere for Flab's fixed factories, which come after V1, and reading the Open Factory Spec. What is under [Still open](#still-open) isn't decided.

## Context

People work with agents in different ways, and often in more than one on the same day. Some talk with one agent. Some let it start others, or hand work to runners elsewhere. Some want fixed steps. The value is in combining them, and no one way fits every job.

An agent works in a harness: OpenCode, Claude Code and so on. A harness has its own subagents, its own tools and its own rules.

An agent that delegates starts others, and those can start more, also on other machines or in a factory in the cloud. In a chat you see only the first one. You want to see all of them, how they belong together and what each is doing, while you talk to the first.

- OpenCode tells about its subagents live. Since November 2026 ACP has a standard form for it too ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)).
- Others use a tree to find your way, and a drawing to see what works at the same time ([what other tools do](../research/precedents.md#attention-and-supervision)).

## Decision

### Every way of working, and none prescribed

**The pieces work alone and together:** one conversation with one agent, an agent that starts the harness's own subagents, a foreman that sends work to runners elsewhere, a fixed factory of Flab, and any mix of these.

**Nothing has to be set up first.** There is no "project", no required foreman and no special mode. Weeks of work can have a [goal with notes](0104-a-goal-and-its-notes.md), which is a work item with others below it, and nobody has to have one.

**The simple case stays as simple as today.** Whoever wants one conversation sees nothing of the rest.

**So a feature that only works in one way of working needs a reason.**

### The harness decides about delegation, and Flab shows it

**A foreman is any conversation whose agent delegates.** There is no second kind of chat. Staying in one or [going through several, one after the other](0019-today.md#the-queue-one-after-the-other) (proposed) is a way to look at them. It hands work to the harness's own subagents, or to runners elsewhere with the harness's own tools: a command, an MCP server or an API.

**The foreman and its harness decide, on their own.** Flab adds no approval, no budget and no limit on how many, and has no operation for delegating.

**What a harness may do is set by its own rules.** If it asks you something, Flab shows that question where it shows all of them ([0057](0057-the-field-is-flabs.md)), and you answer as today. In a run of Flab the runner still says no, and the agent goes on without it.

**Agents get nothing of Flab's by this.** They can't start, answer or cancel anything of Flab's own through Flab. All that they will be able to do is to write the notes of a goal and add items below it, if you allow it ([0031](0031-operations-for-agents.md#two-operations-that-write)).

**Flab's part is the graphical interface.** You see who works for whom, wherever they run, live. You read each one, and see what asks you, what failed, and what it cost if that is known. You talk to those that can be talked to, and stop what the harness or the provider lets you stop.

### One map, as a tool of its own

**The map is the Agents tool.** It follows a conversation or a run, like every other tool. So it can be a panel next to the conversation, or above or below it, and both are always about the same work.

**It's a tree with extra lines.** Each agent was started by exactly one other, so that is the drawing. A second kind of line shows who sent a result or a message to whom. Flab doesn't draw "waits for", unless the engine says so. A run that began in the conversation is a branch, with its stages.

**A second look at the same thing** is lanes over time, which show who worked at the same time and who held up the others.

**Each agent shows** its title, its state, what it does now, for how long, and what it cost if that is known. "The foreman stopped" doesn't mean that its agents did.

**Select one to read** its words and tool calls. If it asks for permission, the map says so, and the question is in Flab's own strip below the conversation, because no tool may allow anything ([0057](0057-the-field-is-flabs.md)).

**Nothing is guessed.** If an engine doesn't tell about its agents, the map says that, and shows only the main one.

### The folded line asks Flab for the map

The conversation has only one line: "4 agents, 2 work, 1 asks you". Pressing it opens the Agents tool in a panel of its own, next to the conversation.

- **The tool asks with `flab.show`,** which it has already for "go to where Flab shows this". What it names is a `flab/agent`. Flab decides what opens: its own map of the conversation that the asking panel shows, directly after it. It doesn't take the tool's word for which conversation.
- **It gives a tool nothing more.** It can't choose another tool, a conversation, a place or a size, and nothing covers Flab's part of the page. Each panel has one map at most, which is used again. Only a map that the line opened is ever moved, until the person pins it or chooses for it. Any other one is only gone to, if it shows the conversation already.
- **It takes a press.** As every `flab.show`, only from the tool that has the keyboard. For a new panel, the browser must also have seen a press in the last few seconds.
- **Closing leads back** to the panel that asked. The conversation puts the keyboard on the line again.
- **The panels of a workspace scroll by themselves,** so that the heading and the navigation stay where they are.

### Every agent is a `flab/agent`, wherever it is

**The map asks for a kind, `flab/agent`, and not for OpenCode.** Whoever knows agents provides them: Flab's own runs and conversations, and external factories through a connection, as for tickets ([0070](0070-providers-and-connections.md)). Its fields and states are in the [model](../model.md#rules).

**There are three separate abilities.** A provider can have one, two or all of them:

| Ability | What the provider does | Example |
| --- | --- | --- |
| **See** | Says which agents there are, who started whom, and how they are doing | A cloud factory's agents on your map |
| **Talk** | Carries a conversation: your words, the answers, questions and "Stop" | A foreman in the cloud, in Flab's own chat |
| **Run** | Takes a piece of work, and brings back a branch and a record | A runner on a server, started by a factory of Flab |

**Each agent says what can be done with it:** `can: [message, answer, stop, wake]`, and in `cannot` why not if something isn't possible now. Flab only shows those buttons. They say what an engine and Flab really offer. "Stop" ends all agents of a conversation or a run, and only an agent that asks can be answered. With OpenCode a message goes to the main agent only, also while its agents work ([0061](0061-a-conversation.md)), because ACP doesn't let a client write to a subagent. Your message can name the selected agent. That is a fact about OpenCode, and not a rule of the map: another engine or factory can allow more, and then the map offers it.

**An agent's parent can be in another connection.** Each has a `ref` and a `parent` reference. So one tree can begin with a foreman in the cloud and have a runner on your computer below it. The link needs a name that both sides know. Without one, there are two trees, and Flab doesn't guess that they belong together ([what is still open](#which-agent-here-an-agent-elsewhere-hangs-below)).

**Each agent says where it is,** and when Flab last heard of it. A lost connection never means that an agent stopped: "Last seen 3 minutes ago".

**The states are the same for all:** queued, starting, working, waiting (such as for its workers or for time), asks you, done, failed, stopped, unknown. The other side's own word is kept and shown next to it. How Forkline's words become these is in [0084](0084-forkline-on-the-map.md).

**What Flab doesn't know is missing.** OpenCode doesn't say why an agent failed, so there is no `why`.

**Flab's own agents come with what they belong to:** `agents` of a conversation and of each visit of a run. Both are trees with one top: a conversation begins with its main agent, and a visit with the agent of its stage. There is no `view.list('flab/agent')` and no `view.read` of one. Agents without a run or conversation of Flab come in a list of their connection ([0084](0084-forkline-on-the-map.md)).

**The main agent of a conversation is `waiting`** when its turn ended and agents that it started still work, because it goes on by itself then ([0007](0007-acp-for-engines.md)).

### The plan and what happens are two kinds

No factory gives both in one place ([what we found](../research/running-factories.md)):

| Kind | What it says | From |
| --- | --- | --- |
| `flab/factory` | **The plan:** stages, who works in them, gates, and where each leads | Flab's own `factory.yaml`, an Open Factory Spec folder |
| `flab/agent` | **What happens:** who works, waits or asks | Flab's runs and conversations, Forkline |

An agent can say its `role`, and the `stage` that it is in now, by the names in the plan. Then the map can put it into the drawing of the plan. Without a plan, there is only the tree. A stage is never the name of an agent, because one agent can go through several.

**The words are those of the Open Factory Spec:** foreman, worker, stage, gate, runner. What only Flab has goes under `x-flab` if Flab ever writes such files.

### Forkline first

Its design is in [0084](0084-forkline-on-the-map.md). You get less than with an agent on your computer:

| Ability | With | What is less |
| --- | --- | --- |
| See | Its tasks, its runs of foremen with their workers, and their pull requests | No tool calls of a worker. Cost is runner time and credits, and not money. |
| Talk | `reply`, `answer`, `wake`, `cancel` | Whole answers, and not word by word. News can be 5 to 30 seconds old. |
| Run | A task or a routine as a stage of a Flab factory | The result is a pull request on the Git host, and Flab gets the branch from there |

It signs in with tokens of its own, kept as decided for Forgejo in [0070](0070-providers-and-connections.md): one is enough, and a second one that only reads is an option.

### The Open Factory Spec is a second format for the plan

It has no word about running, so it can't be the protocol. Flab will draw a folder in that format next to its own factories, then follow it with its own runner, and show the agents of one that runs in another factory. Limits come from Flab, because the format has none. What Flab can't do is refused with its place in the file, and never left out silently. None of it is built: [Factories](../factories.md#relation-to-other-formats) says how.

### No protocol of Flab's own

A provider can speak anything:

| | For | State on 24 December 2026 |
| --- | --- | --- |
| [ACP](https://agentclientprotocol.com/rfds/streamable-http-websocket-transport) over HTTP | **Talk**, because Flab already speaks ACP | A draft. Only stdin and stdout are finished. |
| [A2A](https://aaif.io/blog/a2a-v1-0-a-builder-s-guide-part-1-discovery-tasks-and-clients) | **See** and **run** for whole tasks. It has states such as "needs input". | Version 1.0 since March 2026. Not tried. |
| A command or an API of the factory | Whatever has neither | Possible with [0070](0070-providers-and-connections.md) |

### Order

1. **With [step 23](../plans/wave-4-the-working-day.md#step-23-agents), done:** `flab/agent` with all that a provider elsewhere needs, and Flab as the only provider. It makes the others possible without building the map again, and costs little.
2. **See and talk, before V1:** Forkline on the map, and a foreman there in the same chat, as [step 23b](../plans/wave-4-the-working-day.md#step-23b-forkline-on-the-map). Built, and not tried yet with a foreman run on a real Forkline.
3. **Run, after V1:** runners elsewhere for Flab's fixed factories. A foreman doesn't need it, because it sends work elsewhere with its harness's own tools.

## Rules for what is elsewhere

- **What it says is a report, and no evidence.** "Tests passed" from outside is shown with who said it. Flab's own checks can run on any branch that comes back, after a press ([Check it here](../plans/wave-4-work-everywhere.md#4-check-it-here)).
- **"Stop" is a request.** It names the agents that you saw. If others work by then, nothing is stopped, and you see them and decide again. It says "Asked to stop" until the other side confirms it. Flab only stops processes itself that it started ([0008](0008-one-runner-per-run.md)).
- **Its questions are answered in Flab's own strip,** and the question says where the answer has an effect. "Allow in this conversation" never goes from one connection to another.
- **An agent elsewhere can't start anything on your computer** by saying so. It can ask, and you or a factory that you wrote decide.
- **Before Flab sends work out, you see what leaves your computer** and where it goes. What a foreman sends with its harness's own tools is up to the harness and its rules, and Flab doesn't ask.

## Alternatives

| Option | Why not |
| --- | --- |
| **Ways of working** | |
| Flab approves each delegation | It would hold up work that should go on by itself, and the harness has rules already |
| All delegation goes through Flab, as an operation with Flab's limits and questions | It would only work with agents that know Flab, and prescribe a way of working |
| Limits of Flab's | A second set next to the harness's, which wouldn't hold for its own subagents anyway |
| A coordinator for everything | A small job would pay for planning that it doesn’t need |
| A "project" that holds the goal, the repositories, the memory and the foreman, as in Claude Projects | Everybody would have to choose between it and a product. The parts are useful one by one ([0104](0104-a-goal-and-its-notes.md)). |
| A foreman for each work item | It adds an agent, and its cost, to work that one conversation or a fixed factory does well |
| Only fixed factories | Some work can't be planned as stages ([0004](0004-factories-in-yaml.md)) |
| **The map** | |
| A page of its own for foremen | You would leave the conversation to look at it. A tool fits in any arrangement. |
| The engine's own screen in a terminal | A terminal is a full shell, which tools never get ([0016](0016-named-commands.md)). And the map couldn't know what is on it. |
| Any graph, with lines in every direction | Engines tell who started whom. More would be invented. |
| A node for each tool call | Hundreds of them hide the few that matter. They are in the agent's own view. |
| Wait until Flab has a foreman of its own | What the map needs is the same, and it's useful with the agents of today. Flab no longer plans such a foreman. |
| **Where the folded line opens it** | |
| Inside of the conversation | It has no room when it matters: while an agent asks something, Flab's part below the conversation takes nearly all of its panel, and the tool keeps about one line. That is when "1 asks you" is pressed. |
| Flab's part gives the conversation more room while the map is open | The question and its answers would have to shrink, and they count most |
| A new message, such as `flab.open('agents')` | A way for a tool to open tools. `show` names a thing, and Flab knows where it is shown. |
| The map covers the conversation | It would cover the question, or have no room next to it |
| **Agents as data** | |
| `view.list('flab/agent')` now | Nothing but the map would use it, and it has the run or the conversation already |
| A visit's agents without the stage's own | A run's map would have no top, and no place for the worker and the stage |
| Flab leaves `can` out until something can be done with an agent | A later provider would change what a tool has to read |
| **Agents elsewhere** | |
| A map for OpenCode, and others later | Its limits would be built into the map and the chat |
| One big interface that every factory has to fill | Most could never do all of it. Seeing alone is useful. |
| A page for each external factory | You would have to know where an agent runs before you can find it |
| Flab takes over external factories | They have their own rules, limits and people |
| All three abilities now | There is no second factory to test it with, so it would be guessed |

## Consequences

- Flab can only show what a harness or a provider tells it, so "See" is what matters most.
- You set limits in the harness, or in the factory elsewhere. Flab doesn't stop a foreman that spends too much.
- Flab's fixed factories keep their own limits ([0004](0004-factories-in-yaml.md)), because there Flab is what runs them.
- A conversation, a run and an agent elsewhere have to give the map the same data. The conversation and the run have to know their agents: it's part of their data, and not of the map.
- The agents of a visit include the stage's own, so a tool that counts them as subagents counts one too many.
- "Stop" in a conversation ends its engine, and with it all of its agents, and the button says so. Stopping a single agent works only if the engine offers it, and OpenCode 2.6.6 doesn't say that it does. Work that the foreman sent elsewhere may go on, and is only stopped where its provider offers that.
- Large trees need folding. Finished branches fold by themselves from 30 agents on. 30 agents with two runs stay calm in both looks ([experiment 57](../experiments/0057-does-the-map-stay-calm.md)).
- Another tool can ask for the map in the same way, after a press, if its panel shows a conversation.
- A panel that a person can talk in doesn't follow the talk of another one by itself. Each begins on its own.
- The map's panel is gone after a reload, as every panel that a person opened, until [what you open stays](../plans/wave-4-the-working-day.md#4-what-you-open-stays). The line opens it again.
- The keyboard protection of [0057](0057-the-field-is-flabs.md) stays: for a few seconds after a person typed or answered, Flab takes the keyboard back, also from the map that they just opened.

## Still open

- **A session that you started in a terminal.** OpenCode lists its sessions and can load them, so Flab can continue one. Watching it live while the terminal still uses it needs OpenCode's own API, which is marked experimental. We try that before we promise it.
- Whether an agent of the scope decides about a `when`, as the Open Factory Spec says, or the one that did the stage.
- Whether the first runner elsewhere is Flab's own runner on a server, which already works without the page.

### Which agent here an agent elsewhere hangs below

A foreman that starts work elsewhere does it with a tool call. That call is in the conversation's record, with what it returned, such as the id of a Forkline task. The proposal:

- **If a connection knows that id, the agent elsewhere hangs below the agent that made the call.**
- **It is recorded, and never guessed** from titles or times.
- **Only what a call returned counts.** An id that a model wrote in its text doesn't.
- **Without such an id it stands on its own,** under its connection.
- **The line is only for seeing.** It gives no right over the agent below.

[Experiment 59](../experiments/0059-can-lab-find-the-id-of-work-started-elsewhere.md) looked at what OpenCode 2.6.6 records over ACP, and [0084](0084-forkline-on-the-map.md) has the rule for Forkline from it:

- **A call names its agent,** the main one or a subagent, whose calls arrive in OpenCode's own form ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)).
- **The result isn't always in it.** By default the model calls MCP operations from a script with its tool `execute`. The record names the operations, and the output is what the script returns ([experiment 14](../experiments/0014-lab-as-an-mcp-server.md)). Then the id may be missing, or be one that the model put there. A shell command can print any id too.
- **A call that starts a task is told from one that only lists or reads it,** which returns ids as well, by the name of the MCP tool. A shell command can't be told reliably.

**Open: the same for every other harness,** before Flab draws such a line for it. For Claude Code it is answered and being built: Flab reads its calls and their answers itself, also those of a subagent ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md)). Only the name of the tool is another one.

## See also

[0004](0004-factories-in-yaml.md) · [0061](0061-a-conversation.md) · [0070](0070-providers-and-connections.md) · [0084](0084-forkline-on-the-map.md) · [Factories](../factories.md#foreman) · [Factories that run elsewhere](../research/running-factories.md) · [Step 23](../plans/wave-4-the-working-day.md#step-23-agents)
