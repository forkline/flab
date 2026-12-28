# 0089. Dashboards are configured, and one case measures it

**Accepted** on 24 December 2026, for the direction. Built are the facts of section 1, pull requests as tickets, "works on" (section 3), the columns of section 2 with "older than", panels in a workspace file (section 4), and a work item from a ticket in any panel. Not built: asking for a workspace and judges. The [example for a maintainer](#the-example) is built, and not tried with a real account. What is open is [at the end](#still-open).

## Context

A person should be able to set up a dashboard of their own in a few minutes, in the page or with a short file, and change its columns to their own way of working. Flab doesn't ship such dashboards. One is the test of whether its pieces are flexible enough:

> An open source developer wants a panel of what others ask of them in their repositories: how each request is going, what their agents work on, and what waits for an answer from somebody outside.

With what is built, the list can be had. The dashboard can't:

| Step | Today |
| --- | --- |
| A filter such as `is:open archived:false user:ana org:acme -author:@me` | Works for issues, in a connection to GitHub |
| Forgejo on the same board | A connection for each repository or owner, which can't leave out your own |
| Pull requests from others | Not tickets. Only those that would close an issue show, on its card. |
| A board | By state, repository, connection or milestone in a panel. The Tickets example adds progress, label, person and Project status. |
| Columns of your own | Only by changing the code of the example, or by labels on the tracker |
| Who waits for whom, and how long | A ticket doesn't say who opened it or who wrote last |
| What your agents work on | A run is linked through a work item. A conversation and its agents aren't linked at all. |
| A workspace with all of it | Can't be kept ([step 18](../plans/wave-4-the-working-day.md#step-18-arranging)) |

## Decision

**A dashboard is data: connections, and a workspace file with panels.** Code is for what that can't say. General pieces, and none of them knows this case. **Flab and the connectors carry facts. What they mean, such as whose turn it is, is said in your files.**

### 1. A thing carries facts, and nothing judges them

It extends the kind `flab/ticket` ([0070](0070-providers-and-connections.md)). All are optional, and a missing one is unknown. All can be used in `where`, `sort`, a card and a column.

| Fact | Values | From |
| --- | --- | --- |
| `type` | `issue`, `change` (a pull request) | Connector |
| `author`, `opened` | A name, a time | Connector |
| `from` | Who opened it: `you`, `team`, `outside`, `bot` | Connector |
| `last_from`, `last_by`, `last_at` | Who wrote the last comment or review that wasn't a bot's, and when | Connector |
| `answered` | Has a person of the team ever written: `yes`, `no` | Connector |
| `unanswered_since` | The first word, the opening included, after the last one of you or the team | Connector |
| `draft`, `checks`, `review`, `asks_me` | Each value that an open change has, so a list | Flab, from `changes` |
| `work`, `next_step`, `waiting_for`, `look_again` | The state of the work item made from it, and your notes there | Flab |
| `agents` | Of what works on it (piece 3), a list: `asking`, `working`, `stopped` | Flab |
| `worked_by` | Their engines and factories | Flab |
| `checked_here`, `checked_here_run` | What [your checks said here](0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item) about its newest commit, and the run: `passed`, `failed`, `unknown`, `older` | Flab |

- **`team` is what the tracker says** (on GitHub: owner, member or collaborator), and the names in a setting of the connection. Forgejo only has the names.
- **A connector says only what it saw.** With the last 10 comments, `answered` is `no` only if there are no more than those. Otherwise it is unknown, and `unanswered_since` can be later than the truth.
- **A bot is what the tracker calls one.** An agent that writes with a person's account counts as that person.
- **A connection says what it gives,** in its setting `give`: `issues`, `pull requests` or `both`. Issues alone stays the usual one. A pull request is a ticket of the `type` `change` whose `changes` has itself, so `draft`, `checks`, `review` and `asks_me` are said as for an issue. It also has `closes`, `branch` and `branch_repository`.
- **A format `age`** writes a time as "9 days".

**Settled when the facts were built:**

- **Comments count** for `last_*`, `answered` and `unanswered_since`, and on a pull request reviews do too, but not comments on a line of the code that belong to none.

**Settled when pull requests were built:**

- **A merged one is closed as `done`,** one that was closed without that as `not_planned`.
- **`reason`, `draft`, `checks` and `review` are what the host says.** `checks` and `review` speak of open changes, so a board sorts closed pull requests by `state` and `reason`.
- **GitHub is asked a second question,** only if the connection gives pull requests. By [GitHub's formula](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api) it costs about 4 points for 50 of them, of 5,000 an hour. The question for issues costs what it did, 12. It's worked out and not measured.
- **Forgejo needs more requests.** The list of pull requests is one per 50, and in one repository a second says all branches of 50. With an owner it is one request for each of the first 100. Then, for each open one, its reviews, its checks and, if it has any, its comments. Nothing is asked about a closed one, so who wrote last isn't known there.
- **Forgejo says nowhere which issue a pull request closes,** only the history of the issue. So `closes` is known with `both`, and words such as "closes #3" aren't read.
- **The text is kept as it is,** up to 10,000 characters, with the name of the branch. A link to the session that made it can be read from there later.
- **You count as the team** for `answered` and `unanswered_since`. The opening isn't an answer.
- **An account that was deleted is nobody that is known.** `author`, `from` and `last_*` are left out, and `answered` can't be `no` because of it.
- **If Forgejo can't say who you are and there is no `team`,** anybody could be you. So `from` (except for a bot), `last_from`, `answered: no` and `unanswered_since` are not known, and the connection asks for your name in "Your team". With a `team`, whoever isn't in it is `outside`.
- **Forgejo tells comments in the history that is read for the pull requests anyway,** one page of it, so no request was added. It's the first 100 tickets, and any without a comment.
- **The lists of open changes are empty if there is no open change,** and missing if there is one and nobody says the value.
- **Of several work items** made from one ticket, an open one counts, and of those the newest.
- **`work`, `next_step`, `waiting_for` and `look_again` are your notes,** so they belong to `flab/work`. A tool has them only if it reads that too, and a filter, sort or group by one of them is refused without it, as it would tell what the note says. A panel says `reads: [flab/work]`.
- **`MEMBER` may be missing for a member.** GitHub keeps a membership private unless the member publishes it. That an account that may not see it then gets another answer is what others report. GitHub's documentation doesn't say it, and we haven't tried it. So a member can look like `outside`, and `team` is for that.
- **`where` takes a time only by its age** (section 2). Sorting takes it as it is.
- **`flab check` doesn't list a fact that no ticket says** among what is never known.

This answers part of what [0070](0070-providers-and-connections.md#still-open) left open: Flab adds what only it knows, so that every panel can use it. It works out no progress.

### 2. Columns are rules

It extends `show: { board: … }` and the block `board` ([0015](0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields)).

```yaml
columns:
  - { title: New, where: { answered: no } }
  - { title: Answer them, where: { last_from: outside } }
  - { title: Waits for them, where: { last_from: [you, team] } }
  - { title: Everything else }
```

- **The first line that fits counts.** `where` means what it means in a query: each field has one value or a list, and all have to match. The form shows the same: for each column its title and a field for each condition, such as "Where last_from is", and each column can be moved.
- **Lines with the same title are one column,** which is how to say "or".
- **A line without `where` takes the rest.** Without one, Flab adds "Other". No card disappears, and an unknown fact fits no condition.
- **"Older than" is how a time is asked for:** `{ title: Close?, where: { last_from: [you, team], last_at: { older_than: 30d } } }`. It works in the `where` of a query and of a column, only for times, with the units of `since`. An unknown time never matches. The columns change as time passes, also while nothing else does.
- **`note` can be a list of fields,** each with its own format: `[container, { field: opened, format: age }]`. What isn't known is left out of the line.
- **No "not", no sums and no calculations.**
- **A column's `where` follows no input.** A query's does.

The table of progress of the Tickets example can then be written this way, without its sentence on each card, such as which check failed.

### 3. One relation: works on

A work item, a run and a conversation have `works_on`: the things that they are about, each with its kind, id and address. The address decides, as in [0032](0032-work-items-in-files.md#what-it-was-made-from).

| Who | How Flab knows |
| --- | --- |
| Work item | Its source, and that of the conversation it was made from ([0057](0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once)) |
| Run | Its work item, or the conversation it was made from |
| Conversation | A card that a person sent with a message ([0057](0057-the-field-is-flabs.md#what-goes-along)) |
| Agent | It is that of its conversation or run ([0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)) |

- **Only a person's press makes it.** No tool or agent can claim to work on something.
- **Both directions:** the ticket has `agents` and `worked_by`, and the map of agents shows what works on it. Each row and card of a list or board of tickets can already be made a work item, and Flab shows you its text first. The map of agents can follow a ticket, and shows the trees of all that works on it.
- **It doesn't say that work is going on.** The state of the run or conversation does.
- **It doesn't find work that nobody linked,** such as a conversation where the address was only typed. An agent elsewhere counts only if its provider says what it works on.

**Settled when it was built:**

- **A card that was sent is enough.** It takes no press of its own, also for a question about the ticket. A card that waits or was taken back doesn't count.
- **The card of a work item counts for the ticket that the item was made from.** The card carries the ticket's address, and a conversation keeps the addresses as `works_on`. Only tickets are linked so far.
- **A work item made from a conversation** is on all that was sent to it, also after the item was made.
- **`agents`** is `asking`, `working` (also queued and waiting) or `stopped` (also failed, and a run that was cancelled or interrupted). Of what is done, nothing is said, so a ticket can have `worked_by` and an empty `agents`. Both are missing if nothing ever worked on it, and both need `reads: [flab/work]`, as the notes do.
- **An elsewhere agent is not counted yet.** No provider says what it works on.
- **A panel has no `where: { works_on: "{ticket}" }`.** It knows the selected ticket by its id, and the address decides. The map follows the ticket instead.
- **For a work item, a card isn't enough.** A conversation works on one only after a press of its own, because the notes of a goal come with it ([0104](0104-a-goal-and-its-notes.md)). Its answer has the item as `work`, next to the addresses of tickets in `works_on`. A request says it with `works_on`.

### 4. A workspace file can hold panels

It extends the file of [step 18](../plans/wave-4-the-working-day.md#step-18-arranging). A panel there is a tool (`tool:`), or a `query` and a `show` as in a panel's own file ([0035](0035-one-file-for-a-tool.md)).

### 5. An agent can be asked for a workspace

It extends "ask an agent" ([0015](0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run)), which today writes one tool. It writes a workspace file and panels, and you see them before you keep them. It never writes a connection: it says which one is needed, and you set it up and allow it. How that looks is [decided in 0099](0099-a-workspace-is-a-file.md#with-an-agent), and not built: in the workspace itself, step by step.

### 6. If lines aren't enough, an extension judges

**Designed here, and not built until a real case shows that columns aren't enough.**

A new kind of extension, `judge`. It gets a thing with its facts, and gives back named fields for it.

```yaml
# judges/whose-turn/extension.yaml
kind: judge
title: Whose turn
judges: flab/ticket
gives:
  turn: { title: Whose turn, values: [yours, theirs, nobody] }
main: main.ts   # or main.wasm
```

- **It has no page, no token, no network and no programs, and it changes nothing.** It is TypeScript or WebAssembly in the locked process of [0075](0075-where-typescript-runs.md) and [0075](0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache), without requests. So, as in [0075](0075-where-typescript-runs.md#what-needs-a-yes), it needs no yes.
- **It gets facts and no more,** not the text of the ticket or of a comment.
- **Its fields carry its name,** and are used like any other: `where: { whose-turn.turn: yours }`, in `sort`, in columns and on a card, where they say "by whose-turn". If it fails, they are unknown, and the panel says why. What it gives is cleaned like any text of a stranger.
- **It can be shared** like the others ([0072](0072-what-an-extension-is-made-of.md#adding)).
- **One that asks a model to read the last message** would need the text and a model, and costs money. That is a separate decision.

## The case, configured

With pieces 1 to 5. The file of the workspace [works as it is](#what-can-be-written-today). "Accepted" is whatever you say it is: here a label. A milestone works the same way (`milestone: [v2, v3]`).

```yaml
# connections/mine.yaml
uses: github
title: My repositories
settings:
  filter: "is:open archived:false user:ana org:acme -author:@me"
  give: both
  team: "kim, noor"
```

The filter names a person. With [0101](0101-shared-and-yours.md), a team shares this file without `filter`, and each one says their own.

```yaml
# workspaces/requests.yaml
title: Requests
layout:
  columns:
    - width: 2
      panels:
        - id: requests
          title: External requests
          reads: [flab/work]
          selects: { ticket: flab/ticket }
          query:
            from: flab/ticket
            where: { state: open, from: [outside, bot] }
            sort: unanswered_since
          show:
            board:
              columns:
                - { title: An agent asks, where: { agents: asking } }
                - { title: Agents at work, where: { agents: working } }
                - { title: To close, where: { waiting_for: close } }
                - { title: New, where: { answered: no } }
                - { title: Answer them, where: { last_from: outside } }
                - { title: Accepted, where: { labels: accepted } }
                - { title: Accepted, where: { work: open } }
                - { title: Waits for them, where: { last_from: [you, team] } }
                - { title: Not known }
              note: [container, author, { field: unanswered_since, format: age }]
    - width: 1
      panels:
        - { id: map, tool: flab/agents, inputs: { thing: { follow: requests.ticket } } }
```

### What can be written today

The panel of requests and the map, as above, with made-up tickets: a [test](../../ui/tests/core/dashboard.spec.ts) holds the file, finds each ticket in its column, and sends one to an agent, which moves it to "An agent asks" and onto the map.

### The example

[`examples/workspaces/requests.yaml`](../../examples/workspaces/requests.yaml) is the case as a person would copy it, with pull requests in it. "New workspace" offers it as "What others ask of you", [as a workspace of your own](0099-a-workspace-is-a-file.md#new-ones). A [test](../../ui/tests/core/requests-example.spec.ts) uses the files themselves.

- **The columns, from the first:** An agent asks, Agents at work, Merge or close, To review, Never answered, To answer, Not ready (a draft or failed checks), Accepted, Silent for 30 days, Waits for them. About three of them fit beside a conversation on a laptop, and the board scrolls to the others.
- **An agent that asks has a column of its own, before all others.** A sort has one field, so one column couldn't have them on top.
- **No map of agents.** With it, a question of an agent didn't fit on a laptop's screen without scrolling. The file says how to add it.
- **No line for the rest.** Flab adds "Other" if something fits no line, such as when who wrote last isn't known.
- **A request of a deleted account isn't there.** The panel asks for `from: [outside, team]`, GitHub doesn't say who opened it, and a `where` can't ask for what is unknown.
- **Bots have a panel of their own,** and no request of a person is between theirs.
- **It has no buttons of its own,** such as "Answer with an agent": the format has none. A card is sent with "Add" in the conversation.
- **A column has no words of its own** for what it means or for when it is empty. The file's comments say what each means.

### What it gets wrong

A trial with 13 open issues from outside ([experiment 60](../experiments/0060-who-wrote-last.md)) put at least 4 in the wrong column by who wrote last alone.

| What happened | By who wrote last | What corrects it |
| --- | --- | --- |
| The team answered "we'd like to do this" (twice) | Waits for them, though the work is yours | The label, or a work item: "Accepted" |
| Outside said "that fixed it", or "another project's bug" (twice) | Answer them, though only closing is left | A work item that waits for `close`: "To close" |

A thumbs-up, a label that no line names and a promise ("next week") change nothing either. An accepted issue that nobody answered stays under "New", and one with a new question under "Answer them", as those lines come first.

**To correct a single one,** make a work item from it and say what it waits for. A line for that word, above the others, moves it. The word has to be the same.

Never answered by a person were 4 of the 13, among them one where only a bot that closes old issues had written, and one where only an agent had, with a pull request. They matter most, so they have a column.

**In the page,** when all of it is built: Tools, Connections, GitHub: a title, the filter, "both", the names of your team. Then a new workspace "Requests", "Make a panel": tickets, open, from outside or a bot, sorted by unanswered longest, as a board, with the lines of the columns. Save it into the workspace, open the map of agents next to it, and save.

**By asking:** "Make me a dashboard of what others ask in my repositories: what is new, what I have to answer, what waits for them, and what my agents do with it."

## Three more things that link

Added on 25 December 2026. Of these, the first is built.

- **Who made a pull request:** `made_by`, from what a connection reported, from a link to a session, or from the name of the branch. The last two are claims, and it says so. A run of yours counts as the maker only while the newest commit of the pull request is the one that Flab made the branch at. With another one, or none, Flab says only that it made a branch of this name (`made_by_from: run_branch`), because somebody may have added commits or pushed others under that name. A report of Forkline names no commit, so it counts for the address as it stands. No right and no check depends on any of them. The fields are in [the plan](../plans/wave-4-work-everywhere.md#2-who-made-a-pull-request).
- **`works_on` can name a work item too,** such as a goal ([0104](0104-a-goal-and-its-notes.md)). For that, a card isn't enough: it takes a press of its own, because the conversation then gets the goal's notes. One conversation works on one goal at most.
- **A work item can have links to things elsewhere** that no provider reports, such as a Claude Project. A person adds each one. Flab shows a name and an address, and says that it can't see inside.

## Two other cases

- **All failing checks in my repositories, and who is on it.** Checks of pull requests work with the same pieces: `type: change`, `where: { checks: failed }`, `agents`. A failing check of a main branch isn't a ticket. It needs a kind of its own that connectors give, and today Flab only takes `flab/ticket` from them. Rules and "works on" then work for it unchanged.
- **Customer tickets by age and by the agent that works on them.** A connector for that tracker says `opened`, `from` and `last_from`. Then `sort: opened`, the age on the card, and columns by `worked_by`.

## Alternatives

| Option | Why not |
| --- | --- |
| A dashboard for maintainers that comes with Flab | It would be one way of working, and the next one needs another |
| The connector or Flab gives "whose turn" | It is a judgement, it was wrong in 4 of 13, and you couldn't change it |
| Judges from the start | Lines in a file may be enough, and you can read them |
| Columns in code, as today | Not without code |
| A language with expressions | It grows without end, and a form can't show it |
| A second kind for pull requests | Every board and rule would be written twice |
| A filter of the tracker in each panel | A panel would ask the tracker, and each filter needs a yes. `where` narrows what a connection gave. |
| Link agents to tickets by searching their words | A guess, and a stranger's text could make the link |
| A dashboard that is one tool with code | It works today for what a ticket says, and everybody would write their own |

## Consequences

- Every connector has to say more. On GitHub, the whole question, with the last 10 comments and the pull requests, costs 12 points for 50 tickets, of 5,000 an hour, and cost 12 without the comments too ([experiment 60](../experiments/0060-who-wrote-last.md)).
- A filter still gives 500 tickets, and GitHub's search stops at 1,000. A large project needs several connections.
- `flab/ticket` gets new fields, so an older Flab ignores them.
- A connection to GitHub asks for its yes again after the update, as after every change of a connector that runs a program ([0075](0075-where-typescript-runs.md#what-needs-a-yes)).
- A column by who wrote last is a first sort and not the truth.
- Today doesn't follow your columns ([0019](0019-today.md#what-needs-you)).

## Still open

- A fact `assigned`, with `you`, `others` or `nobody`, so that a shared panel can ask for what each person has ([0101](0101-shared-and-yours.md)).
- Whether the map shows everything that works now, without a ticket. That needs a list of all agents ([0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)).
- A better word than `judge`.

## See also

[Step 22](../plans/wave-4-the-working-day.md#step-22-tickets) · [0070](0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example) · [0081](0081-every-way-of-working.md#one-map-as-a-tool-of-its-own)
