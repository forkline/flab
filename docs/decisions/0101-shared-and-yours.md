# 0101. What is shared, what is a default that you can change, and what is only yours

**Accepted** on 25 December 2026 · Completes [0070](0070-providers-and-connections.md), [0089](0089-dashboards-are-configured.md) and [0099](0099-a-workspace-is-a-file.md)

## Context

Colleagues want the same workspaces and the same tools, and each has another account, another filter for the tickets, or another idea of when something is old. Today they can't:

- **A connection is one file in the Flab repository,** with its filter and the path of a token's file. Two people can only differ by changing it for each other.
- **GitHub is asked with the account that `gh` uses at that moment.** So one computer can't ask with two.
- **A tool can remember things, but it can't say what can be set.** Whoever wants it a little different has to copy it.

## Decision

### The rule

Everything that can be set belongs to one of three groups. Ask in this order, and stop at the first yes:

> 1. **Is it about you or your computer,** so that it would be wrong or useless for a colleague? Then it's **only yours**.
> 2. **Would the team misunderstand each other if it were different?** Then it's **shared**.
> 3. **Otherwise it's a preference.** Then it's a **shared default, and yours wins**.

| Group | Where it is | Who changes it |
| --- | --- | --- |
| **Shared** | The Flab repository | Whoever changes the file, for everybody. If you want another one for yourself, you make a copy. |
| **Shared default, yours wins** | The default in the Flab repository, yours in Flab's data folder | You, for yourself. "Save to the file" makes it the default for everybody. |
| **Only yours** | Flab's data folder, or this browser | You. Flab never writes it into the repository. |

Two groups weren't enough. With "shared or yours" nobody could say where a preference belongs, such as "from the last 7 days".

**Whoever adds something that can be set names its group,** in the decision or the document that describes it. A setting that is in none of the three, or in two, isn't finished.

### What belongs where

| | Shared | Shared default, yours wins | Only yours |
| --- | --- | --- | --- |
| **Workspace** | | Which panels there are, their places and sizes, what follows what. Yours is a whole arrangement ([0099](0099-a-workspace-is-a-file.md)). | The order of the workspaces, hidden ones, the first one |
| **Panel, tool** | Its code or file, its `query` and columns, which settings it has | The values of its settings | What it remembers |
| **Connection** | Its name, the tracker | The filter, the server, `team`, whether you use it at all | The account, where the token's file is |
| **Yes to a command or a connection** | | | Always, for each person and each computer |
| **Product** | Its [notes](0106-notes-of-a-product.md), repositories, checks and factory, its automations and the [declared ones](0021-triggers-in-products.md#one-that-lives-elsewhere) | | Where they are on this computer, which automations are on |
| **Factory** | Stages, workers, engine and model | | Limits for one run |
| **Engine** | Its name | | The command that starts it, the engine of your conversations and for making tools, and the [usual model of each](#the-model-of-each-engine) |
| **Look** | Theme files, once you can add some | | Which theme, where the navigation is |
| **Off** | | | Which tools, connectors and workspaces are [off](0105-the-recovery-screen.md#off) |
| **Your day** | | | The daily file, work items, [goals and their notes](0104-a-goal-and-its-notes.md), which product notes are put on a work item, conversations, runs, [your own automations](0021-triggers-in-products.md#one-of-your-own) |

**A secret is in no group.** A token is in a file of its own or in the sign-in of `gh`, and never in a file of Flab.

**The cases that are hard to place:**

- **A filter for tickets is two things.** What a panel is about, such as open bugs, is its `where`, and shared. Which tickets you get at all is the filter of the connection: a default, and yours wins.
- **Moving, adding or removing a panel** is yours until "Save to the file". Then it's a change for everybody.
- **The model of a factory is shared,** because otherwise its results can't be compared. The one that you talk to is yours.
- **The name of a connection is shared, and the account behind it is yours.** That is why one workspace works for both.

Only two things are new: settings of tools, and your side of a connection. The others are already so.

### 1. The name of a connection is the joint

A workspace, a panel or a tool never holds an account, a token or the filter of a tracker. It asks for `flab/ticket`, and where it matters it says `where: { connection: work }`. What `work` is, each person can say for themselves.

**A file in the repository is a suggestion.** Yours has the same name and the same form, in `connections/` of the data folder:

```yaml
# connections/work.yaml, in the Flab repository
uses: github
title: Work
settings: { filter: "is:open assignee:@me org:acme", team: "kim, noor" }
```

```yaml
# connections/work.yaml, in your data folder
uses: github
settings: { filter: "is:open assignee:@me repo:acme/shop", account: ana-work }
```

- **Each value for itself:** yours, otherwise the file's, otherwise the usual one of the connector. An empty text is a value too. There is nothing else on top.
- **Often you need nothing of your own.** `@me` in a filter of GitHub is whoever is signed in, and the facts say `you` ([0089](0089-dashboards-are-configured.md#1-a-thing-carries-facts-and-nothing-judges-them)).
- **One that is only yours stands alone,** with a `title`. So a private account is a second connection that no colleague sees.
- **A shared one may leave out what each person has to say,** also a setting that the connector needs. `flab check` names it, and it's no mistake.
- **Only you change yours:** on Flab's page, or in the file. A tool, an agent and a program with Flab's token get no.
- **"Not here"** turns a shared one off for you (`off: true`), such as a tracker that you can't sign in to.

**What is about a person is marked by the connector,** with `yours: true` at the setting. A token's file is always marked. The page writes such a value only to yours. A person can still write it into the shared file by hand: a path such as `~/.config/flab/forgejo-token` is no secret, and if a team agrees on one, nobody has to set it. If it's a path with a home folder in it, `flab check` says so. A setting for a token's file never takes the token itself.

**A workspace that needs a connection that you don't have says so in its place:** "This asks the connection `work`", with "Set it up". The form is filled in as far as the shared file goes, and only what is missing is empty.

### 2. Two accounts on one computer

**Forgejo and Forkline** need nothing new: two connections with two files.

**GitHub** gets the setting `account`, marked as yours. `gh` can be signed in with several accounts, and uses one of them. The connector says how to ask for another:

```yaml
runs:
  gh:
    install: Install it from https://cli.github.com. Then sign in with `gh auth login`.
    account: { is: "{account}", ask: [auth, token, --user, "{account}"], as: GH_TOKEN }
```

Flab asks `gh` for that account's token and gives it to the `gh` that it starts for the connector, in its environment. It keeps the token nowhere, and shows it to nobody. A connector with `runs` could get it anyway, which is why it needs your yes ([0075](0075-where-typescript-runs.md#what-needs-a-yes)). The question names the account. Without `account`, everything is as today.

### 3. Your yes is about what comes out

A yes stands for the values as they are after both files are put together. One thing is new:

> **As soon as a value of your own is used, and somebody else can change where it goes** (there is a shared file, or the connector isn't Flab's own), **Flab needs your yes.** Setting the value on Flab's page is that yes. It covers where the values can go, so Flab asks again when a server is different, and not for another version of the connector's code ([0075](0075-where-typescript-runs.md#what-needs-a-yes)).

Without that, a connector that only reads one server without a token needs no yes, and a stranger's repository with a connection of the same name would get your values. A connection without values of your own is as before.

| What happens | What Flab does |
| --- | --- |
| A `git pull` changes a value that you have set yourself | Nothing. You still use yours. |
| It changes one that you use | Nothing, if it is a filter. For a server, or a word of a command, it asks again, says that the value comes from the shared file, and shows the difference |
| It changes the server, and the token's file is yours | It asks again before the token goes anywhere. That is already so. |
| It changes `uses`, and yours was made for another connector | Yours isn't put on top any more, and Flab says so. An account or a token's file for one tracker never reaches another. "Not here" still holds. |
| A connector in the repository takes the place of Flab's and makes a token's file of yours a plain value | The connection is broken, and nothing is asked. What is about you in Flab's connector stays so in the other one. |
| You change yours on Flab's page | Nothing. Saving it is the yes. If a colleague changed where it goes before that, the question about their change stays |
| The shared file is renamed or gone | Yours stays, with what it says itself. Flab says that the shared one is gone and what is missing. "Keep it as mine" or "Remove". |

### 4. Settings of a tool: "different behaviour at X"

A tool or a panel says what can be set, in the words that connectors have:

```yaml
# tools/lately/extension.yaml
kind: tool
title: Runs lately
settings:
  factory: { title: Only this factory, hint: fix, optional: true }
  period: { title: From the last, choices: [7d, 30d] }
query: { from: flab/run, where: { factory: "{factory}" }, since: "{period}" }
show: list
```

```yaml
# in a workspace: for everybody
- { id: lately, tool: local/lately, settings: { period: 30d } }
```

- **A setting is one line of text, or one of some `choices`,** of which the first is the usual one. No numbers, no lists, no secrets.
- **Yours is in the page,** under `⋯` and "Settings". It counts for this panel in this workspace. It isn't part of what you arranged, so a workspace doesn't become your own copy because you like 7 days better.
- **In `where`, `"{factory}"` stands for the value,** as it does for an input today ([0015](0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields)), and so in the `where` of a column. Without a value, the condition is left out. `since` takes one with choices. There is nothing to calculate with.
- **Code** reads `flab.settings.period`, and hears of a change.
- **In a panel inside a workspace file,** where it is made and set in one place, it is `factory: { title: Only this factory, value: fix }`.
- **If a setting or a choice is gone,** your value waits and the shared one counts. Flab says so.

**No `{me}`.** Your name is another one in each tracker, and only the connector knows it. So it says `you` in a fact, as in `from: you`. Who has a ticket gets such a fact too: `assigned`, with `you`, `others` or `nobody`.

**No `where` of yours on top of a shared panel.** Nobody could say why a colleague sees something else. If people differ there, it's a setting. If you want another panel, arrange your own.

**A tool with commands waits for "Open it" again** if the shared file gives it another setting, as with its inputs ([0099](0099-a-workspace-is-a-file.md#what-a-file-can-cause)). Yours doesn't, because you set it.

### 5. What you see

- **Where a value comes from is said only if there are two:** "Only here. In the file it's 30d", with "Back to the file".
- **What you set in the page is yours first,** also a new connection. "Save to the file" is a commit, as for a workspace.
- **"Save to the file" lists your values, each with a tick: "in the file too".** No tick is there at the beginning, but in a new connection all are, except for those marked as yours. Those have none, and can't get into the file this way. Flab warns if your home folder or a value that is marked as yours is in the text anyway, such as your account's name in a `where`.
- **If a workspace asks a connection that only you have,** the plan says so and leads to it.

**A person alone** sees one form with "Save", and no word about colleagues or sharing. The page only says "only here" and "in the file", as it does for workspaces. Without a Flab repository there is no file, and neither of the two. With one, "Save to the file" is also the way to a second computer.

**On two computers,** each has its own side, because the accounts, the token's files and the yes are of that computer. Flab copies nothing between them.

**A team begins like this:**

1. Somebody makes a workspace and its connections in the page, saves both to the file and pushes.
2. A colleague clones the repository, names it in `settings.json` and opens Flab. The shared workspaces are in the navigation.
3. GitHub, signed in with `gh`: one yes, and the board has their own tickets. Forgejo: public ones are there at once, and for the others they write one path under "Change".

### 6. Settled while building parts 1 and 2

- **Yours holds only what differs.** Saving writes a value to your file if it isn't what the shared file (or the connector) says, or if you had it there already. "Back to the file" takes it out. Saving in the page makes no commit and shows no plan. It asks nothing after it, unless it would allow something that the form didn't show.
- **The title of a shared connection is changed in the file,** not in the page, as its name is shared.
- **About you are** a token's file, what is marked `yours: true`, and `mcp_server`, which is the name in your harness. Flab knows that one itself: marking it in the connector would ask everybody with Forkline for a yes again.
- **Every needed setting that a shared file leaves out** is a note of `flab check`, not only those about a person. Until it's set, nothing is asked, and the connection says "It needs your own: …".
- **"Set it up" is only for what is needed and nobody has said.** A setting that can be empty, such as the file of an optional token, is under "Change".
- **A file of your own with mistakes is never written over.** "Remove" takes it away.
- **"Save to the file" is there only if something of yours could go into it.** For a connection it is called "Share with your team", because few who set one up know that it is a file, and "Back to the file" is "Use the shared one".
- **A broken file on either side breaks the connection,** and nothing is asked. So a "Not here" never gets lost silently.
- **One whose shared file is gone isn't asked** until you choose "Keep it as mine".
- **Yours for another connector** is replaced when you save in the page.
- **The question says where values are from** ("From the shared file: …", "Only here, from your own file: …") if you have values of your own, or if it is asked again. The words aren't part of what you allow, so nobody is asked again for them.
- **"Remove" takes both files.** For a shared one that is a commit, with its plan.

### 7. Settled while building part 5

- **The values go to the tool as data,** by name, and only those that it declares. Flab puts none into a command. What a tool with code passes to its own command is its own doing, which is why a tool with commands waits again when the file sets another value for it. That yes is for the wiring and that panel's settings, so a setting of another panel asks nothing.
- **Yours is kept by workspace and by the `id` of the panel,** in `workspaces/<name>.json` of the data folder, apart from what you arranged. A panel that is only open for now, or has no `id` in its file, can't keep one, and the form says so.
- **What you set stays with its panel.** When you remove the panel it waits, so that Undo and “Bring it back” have it again. No panel that is added later gets its `id`, so it never gets those values. A file that somebody else writes can still use the `id` again, and then they count.
- **What the file sets isn't part of an arrangement.** Also in your own arrangement it is what the file says now.
- **A setting that has no `choices` and isn't `optional`** has to be said first. A panel asks for it, and nothing is asked until then.
- **A panel that declares a setting and uses it nowhere is a mistake,** as with an input. So is one name for an input and a setting.
- **The form for making tools can't declare one.** It keeps those that a file has.
- **"Save to the file" needs no arrangement for a ticked value.** Without a tick and without one, there is nothing to commit, and Flab doesn't make a file from its own template for that. The yes to the plan is for the ticks too.
- **A value that the tool no longer takes gets no tick.** It keeps waiting.
- **A name of a person** is the name and e-mail that Git has for you, the account of this computer, and what your connections say about you. Flab only warns: it can't know every name, and a factory can be called like somebody.

### The model of each engine

A model is written as one engine calls it, so the usual one belongs to the engine and not to a use of it. `settings.json` has one for each engine that you want to say one for:

```json
{ "models": { "opencode": "provider/model", "claude": "opus" } }
```

For a new conversation, a request for a tool and a first run, the strongest counts:

1. The model chosen for this conversation or request.
2. The usual one of its engine, in `models`.
3. Only for a new conversation: what you chose in the one that you began last, if it was with this engine.
4. The engine's own. Flab says nothing then.

**The engine of a new conversation is found in the same order:** the one of `settings.json`, then the one of the conversation that you began last, and then one that is on this computer and answered its check. Until January 2027 the last conversation didn't count, so after a reload the field offered another engine than the one that you had used all day. Only what you began on Flab's page counts, with an engine that is still there: not what an agent, a command, an automation or a tool began, and not one that makes a tool. The model of one whose message can't go isn't taken over, because that model may be the reason. The mode that you chose last with an engine is remembered in the same way, for all products, since 2 January 2027 ([0057](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own)). Until then it never was.

Nobody gets the model of another engine. Flab keeps how much effort each model can take with the list of its engine, and has no usual effort of its own: without a choice for the conversation, it is the one of the conversation that you began last, if it is with the same model, and else the engine picks. A factory names its model itself, and a first run writes the one that counts into it.

**Older files keep their meaning.** `conversation.model` and `tool_maker.model` were written for the engine beside them, and without one for OpenCode. Each counts for that use and that engine while `models` says nothing of the engine. Saving a usual model leaves them in the file, so taking it back brings the older one back.

**The list to choose from is what the engine said,** as the choices of the `model` setting of an ACP session, with their groups and descriptions. Flab hears it whenever a session opens anyway, in the check, a conversation or a run, and keeps the last one in its data folder, with the time and the engine's version and path. So a page has it at once, and it can be old. A person can have an engine asked anew, which opens a session and deletes it, and asks nothing of a model. One engine is asked once at a time, with the time limit of the check.

- **A list can be incomplete,** and an engine can offer no choice, so a model can always be written by hand. Whether it is there, the engine says when it is set, and a message waits until then.
- **Every text in it is a stranger's.** An engine sends it, and a project's own settings of an engine can add to it, so it can differ from one folder to the next and the last one is kept. Flab limits how many and how long, and drops what can't be seen.
- **The engine's own is what a new session has.** A session that is loaded again can have the model that somebody chose, so it doesn't count.
- **The mode in which a new session begins is kept with it,** and those to choose from, before Flab sets one that somebody chose. In a conversation that is after its model is set, because a model can lack a mode or bring one. Flab keeps the last one of all, the one of an empty folder, and the one of each of the last 50 places, where a private copy of a repository and the person's own folder are two. A session that is loaded again says nothing of the settings, and neither does a stage of a run about a place. What an older Flab wrote has none of it, so there the mode isn't known until the engine starts again. A place of a kind that only a newer Flab knows isn't known either, and stays in the file as it is. [The field](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own) says it before the first message.
- **In a conversation the model can change,** from the next message on. Flab keeps what was chosen beside what the engine says it uses. Taking the choice away sets nothing back: the engine goes on with what it has, so going back to its own means choosing that one. So the [list in the field](0057-the-field-is-flabs.md#the-engine-and-the-model-are-in-the-field) of a conversation has no "none chosen", and offers the usual one, or else the engine's own, first and by its name.
- **The record names a change once,** before the first message that it counts for. An engine that starts again has its own model for a moment, which the record leaves out if another one is chosen.

## Left out

- **Sides in between,** such as one for a department, and different values for each product
- **Yours in Git, or sent to another computer.** The files are plain, so you can copy them.
- **Settings for a whole workspace,** which several panels use
- **A setting in `group`, `sort` or `show`,** and more types
- **Another engine or model of yours in a shared factory.** Its runs couldn't be compared.
- **Another name for a shared connection.** Yours takes the shared name.
- **Rights.** Whoever can read the repository sees all that is shared. What each person sees of a tracker is what the tracker lets them.

## Alternatives

| Option | Why not |
| --- | --- |
| Your file instead of the shared one, as a whole | The first person who sets an account would never get another repository in the filter |
| Refuse a token's path or an account in the shared file | It's no secret, and a person alone would have to know about two files |
| Connections only in the data folder | Each colleague would find out the server and the filter alone |
| A file per person in the repository, such as `people/ana.yaml` | Others would see it, and each change would be a commit |
| The shared file with places to fill in, such as `{account}` | It says the same as leaving it out, with one more thing to learn |
| `gh auth switch` before each question | It changes the account of your terminal |
| A folder of settings of its own for each account of `gh` | We don't know whether its sign-ins stay apart in the keyring. Not tried. |
| Two groups, shared or yours | A preference would have no place, or two |
| Settings of the tool, the same in every workspace | Two panels of one tool couldn't differ |

## Consequences

- `connections/` in the data folder can say who you are at a tracker, so only you can read it.
- An existing connection in the repository goes on as it is, also with a token's path.
- A shared filter that changes often asks everybody for a yes each time, because `gh` is a program. That is the price of [0075](0075-where-typescript-runs.md#what-needs-a-yes).
- Somebody who has set `team` for themselves doesn't get a name that is added to the shared one. The form shows both.
- A setting reaches the tool, so a tool of a stranger knows it.

## See also

[The parts](../plans/wave-4-the-working-day.md#shared-and-yours) · [0003](0003-definitions-and-records.md) · [0015](0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original)
