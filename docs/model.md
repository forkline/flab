# Shared model

**Status:** agreed on 23 December 2026, except the open points below.

The shared model is Flab's equivalent of the open document in a design tool: every tool and agent works on it. It has to stay small, because everything depends on it.

## Definitions

Files in your Flab repository, a Git folder. You write them, review them and share them. What of a setting is shared, and what is only yours, is a [rule of three questions](decisions/0101-shared-and-yours.md#the-rule).

| Concept | What it is |
| --- | --- |
| **Product** | Something you build: what it is for, its repositories, checks, notes, cases, default factory and automations |
| **Note** | Something learned or decided about a product, linked to the code it describes: one Markdown file in `products/<product>/notes/`. With a question and its answer it is a decision. See [0106](decisions/0106-notes-of-a-product.md). Not built yet. |
| **Case** | A reusable test for factories: a task, a starting commit and how to judge the result |
| **Factory** | How work gets done: stages, workers, limits, checks and points where a person decides. See [Factories](factories.md). |
| **Automation** | What starts work by itself, and where it lives: of a product, elsewhere, or your own. Only those of a product and declared ones are in this folder. See [0021](decisions/0021-triggers-in-products.md). Not built yet. |
| **Workspace** | An arrangement of tools and what each one follows, as a file |
| **Extension** | A tool, engine, connector or checker |
| **Connection** | A connector that you set up once, with a name and settings, such as your GitHub tickets. Never with a secret. |

## Records

Kept in Flab's own storage. Work produces them.

| Concept | What it is |
| --- | --- |
| **Work item** | One piece of intent. It can start as a one-line question with no repository, ticket or product yet. It is open or closed. It can have a next step, something it waits for and a date to look again. |
| **Goal** | A work item with others below it, or with notes. It is no kind of its own. See [0104](decisions/0104-a-goal-and-its-notes.md). |
| **Notes of a goal** | One text that the conversations on a goal share, with all its versions. What everybody should know is a **note** of the product. Not built yet. |
| **Conversation** | What you and an engine said to each other, and the folder it works in. It has no result and is never finished. |
| **Session** | What an engine keeps of a conversation, or of a worker in a run. Flab only has its id. |
| **Run** | One factory version working on one work item from one starting commit. One that [checks a branch from elsewhere](decisions/0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item) has a work item only if one was made from that pull request. |
| **Evidence** | An immutable result: a diff, check result, log, screenshot or measurement, with who produced it and from which commit |
| **Experiment** | A question, the cases and factory versions being compared, their runs and the conclusion |
| **Decision** | A question for a person, its options and evidence, and the answer. It covers a run that is waiting as well as promoting a factory. Those of a run are part of its record. One to keep is a **note** with the question, options and answer ([0106](decisions/0106-notes-of-a-product.md)). |

## Things from elsewhere

| Concept | What it is |
| --- | --- |
| **Repository** | An address with its host, such as `github.com/acme/shop`. It has no file and no settings in Flab. Everything that has the address can be asked for by it: it is the fact `repository`, a list. See [0103](decisions/0103-a-repository-is-an-address.md). |
| **Ticket** | An issue in a tracker, as its connection gives it. Flab keeps it only while you look. A work item can be made from one. |
| **Day** | The agenda and the tasks in your own file for today. Flab reads it when somebody looks, and keeps nothing. A task can become a work item. See [0019](decisions/0019-today.md#the-daily-file). |
| **Agent elsewhere** | An agent, a foreman or a runner that a connection tells about, such as a run on Forkline. It is a `flab/agent` like Flab's own, with its `place` and when Flab last heard of it. Flab keeps it only while you look, and what it says is a report and no evidence. See [0081](decisions/0081-every-way-of-working.md#rules-for-what-is-elsewhere). |

A ticket has few fields that every tracker has, and what is missing isn't known. See [0070](decisions/0070-providers-and-connections.md#the-format).

## How they fit together

```
 Product ──< Work item ──< Run >── Factory version
    │                       ├──< Session
    │                       ├──< Evidence
    │                       └──< Decision
    ├──< Conversation ──< Session
    └──< Case ──< Experiment ──< Run
                      └── Decision: promote a factory version
```

The loop: a **work item** gets a **run**, which leaves **evidence**. If you had to rescue it, it becomes a **case**. An **experiment** tries factory versions on your cases. A **decision** promotes the best one to the product's default.

## Rules

**Identity**
- A reference is `connection + kind + id`, plus a revision when the exact version matters. Task 42 in two systems is two different things.
- Flab never links things because their names or numbers match. A person, tool or agent creates each link, and Flab records who. An address with its host isn't a name: two things with the same one are about the same thing.
- Kinds have an owner, such as `flab/run` or `acme/migration`. Extensions can add their own, so the core doesn't need to know about every kind of work.

**Things of an extension's own kind**
- Each is a file with a line for every change: all of its data, when, and who asked. See [0003](decisions/0003-definitions-and-records.md#shared-things-are-files-that-only-grow).
- A change names the revision it is based on. Flab refuses it if there is a newer one, whatever changed, because Flab doesn't know which fields belong together.
- Removing one keeps its file and history. Removing the extension changes nothing.

**Work items**
- An item can wait for a `person`, a `deployment`, a `date` or something in your own words (`text`).
- The date to look again is a day, or a moment in a time zone. A day begins at midnight wherever you are.
- An item is due when that day or moment comes, or the date that it waits for. It still waits until someone says that it doesn't.
- Every change stays readable: what it said before, when it changed and who asked.
- A change names the revision it is based on. Flab refuses it if someone else has changed the same field since.
- A finished run never closes its item. After a run that succeeded, Flab says that closing could make sense.
- One that was made from something, such as a ticket or a conversation, says from what. That never changes, and agents read its text as information. See [0032](decisions/0032-work-items-in-files.md#what-it-was-made-from) and [0057](decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once).
- An item can be part of one other, in two levels. Closing one closes nothing else.
- Each item is a file. See [0032](decisions/0032-work-items-in-files.md).

**Conversations**
- A conversation is `working`, `asking`, `ready` or `interrupted`. It can be about any number of things, or about nothing.
- An answer in it is Markdown, and can have [blocks](blocks-in-answers.md) that Flab draws. They are what the agent says, and never a state of Flab's.
- It has one main agent, which can have others below it. It is `working` as long as one of them is, also when the main one has answered.
- It works in a private copy, in your own folder if you choose that, or in an empty one. Without a product, it can also work in your Flab repository itself, so that an agent can change your definitions there.
- A work item, a run or a branch can come from it, only when you ask. They link back to it.
- It stays until you delete it. Then Flab's folder with its text is really gone. The engine is asked to delete its part too.

**Runs**
- A run pins everything that can affect its result: factory version, starting commit, engine, model and settings. It also carries the stages of that factory, so you can see the whole way and not only the part it took.
- Each run works in its own copy of the repository. Flab never touches your checkout, and uncommitted changes are included only if you say so.
- A run is `queued`, `running`, `waiting`, `finished` or `unknown`. How it finished is separate: `succeeded`, `failed` or `cancelled`.
- An agent saying "done" is not success. The core runs the checks itself. Failed runs keep their diff and evidence.
- Trying again creates a new run. History is never rewritten.
- A visit has `started` and `ended`, and a run lists under `asked` when its questions were open.
- A visit to a stage lists its `agents`: the stage's own agent first, then those that it started, and those that they started. The stage's own agent is there only if an engine worked on the stage. A conversation lists its `agents` the same way, and begins with its main one.
- An agent's words never count as those of the stage's own agent.
- A stage ends when all of its agents are done. See [0007](decisions/0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more).

**Agents**
- Each is a `flab/agent`: `ref`, `parent` (a reference, which can lead to another connection), `id` (its name inside of its conversation or visit), `title`, `state`, `started`, `ended`, `doing` (the latest tool call), `asks`, `waits_for`, `tokens`, `cost`, `role`, `stage`, `place`, `seen` and `spans`. One of a connection can also have `word` (the other side's own word), `why`, `url`, `container`, `since`, `seconds`, `session`, `task`, `unread` and `reports` (see [Write a connector](connectors.md#agents-instead-of-tickets)). What nobody says is missing.
- `spans` says when it was `there` (it ran), `working` (it had a turn), `waiting` (for agents that it started) or `asking`, each with `from` and, when it is over, `to`. Only what the record has: the agent you talk to has its turns, its waits for others and its questions, and, while it waits, one `working` stretch for each burst of what it does by itself, up to the last thing that was heard (a burst ends after a minute without). The others have when they ran and when they asked, and not when they waited for their own. What something that you said earlier decided isn't a time that you were asked.
- It is `queued`, `starting`, `working`, `waiting`, `asking`, `done`, `failed`, `stopped` or `unknown`. `done` says nothing about its work, and `unknown` means that nobody saw its end.
- `can` says which of `message`, `answer`, `stop` and `wake` are possible now, and `cannot` why the others aren't. See [0081](decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is).
- The main agent of a conversation is `waiting` when its turn ended and agents that it started still work. `waits_for` counts them.
- `role` and `stage` are names from the plan of a factory, which is a `flab/factory`. One agent can go through several stages, so a stage is never the name of an agent. See [0081](decisions/0081-every-way-of-working.md#the-plan-and-what-happens-are-two-kinds).

**Who asked**
- Starting, answering, resuming and cancelling a run are recorded with who asked: a `person` on Flab's page, a `tool` that the page names, an `agent` in a run, your `account` through a command or the API, or `flab` itself.
- What Flab only heard from the client is called a claim, such as `claimed_name`. See [0027](decisions/0027-signing-in-a-page.md#who-asked).
- What an agent reads through Flab is recorded with its visit.

**Actions**
- Anything that changes the outside world is recorded before it is sent, with who asked, the target and the exact content.
- An action of an extension ends as `done`, `refused`, `failed` or `unknown`. See [0003](decisions/0003-definitions-and-records.md#a-journal-before-anything-happens).
- If the reply is lost, its result is `unknown`. Flab asks the other system what happened and never blindly repeats the action.
- Flab doesn't assume that one thing implies another: a passing run doesn't close an issue, and a good experiment doesn't deploy anything.

**Knowledge**
- A note says which files it is about and where it came from, with addresses that mean the same on every computer. When those files have changed since somebody confirmed it, Flab says how many, and not that it is wrong.
- An agent gets in full the notes that a person chose for the work and those about files that the work item names, up to a limit, and the others as a list. They are information, and not instructions. A rule for every time belongs in the repository's `AGENTS.md`.
- Only a person on Flab's page has Flab commit a note.
- Flab keeps the full history of the sessions it starts. It's the raw material for improving factories.

**Experiments**
- Compare case by case. An average must not hide a case that got worse.
- Changing the judge means judging both sides again.
- A check that was skipped, or a result that is missing, counts as unknown, never as a pass.

## Tools and the model

A tool receives references to what it should show, reads what it's allowed to, and can publish a selection. In a workspace, each input is either **pinned** to one thing or **following** another tool's selection. Following is always your choice, and a pinned view never moves on its own. Two tools can't follow each other, also not by way of a third.

A tool with code may read the kinds that it follows and the kinds that it saves. Every other kind has to be in its `reads`, and Flab shows you all of them. See [0017](decisions/0017-tools-communicate-through-flab.md#a-tool-may-read-what-it-follows-and-what-it-saves).

## Example

1. You ask why a receipt is one cent off. That is a conversation, and you turn it into a work item.
2. You agree on the rounding rule. It becomes a note on the product.
3. You run the work item through `solo` and `implement-then-review`, two factories, from the same commit.
4. `solo` passes the tests but breaks refunds. You save that as a case.
5. An experiment runs both factories on all your cases, three times each.
6. You decide to promote `implement-then-review`. The decision links to the evidence behind it.

## Open

- How long to keep records, and how to export or delete them.
