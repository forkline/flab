# Wave 4, second half: work everywhere, seen in one place

Added on 25 December 2026. Work can start, be coordinated and run anywhere. Flab is the one place where you see it together, decide, and check what came out.

Every piece of work has four sides, and tools differ in which one they ask for first. **Flab asks for none first.** You begin with any of them, and find the others from there.

| Question | In Flab |
| --- | --- |
| **Why?** | A work item, and above it a goal ([0104](../decisions/0104-a-goal-and-its-notes.md)) |
| **Who?** | A conversation, and the agents and runs that it starts ([0081](../decisions/0081-every-way-of-working.md)) |
| **Where?** | A repository ([0103](../decisions/0103-a-repository-is-an-address.md)), and the product that says what is correct there |
| **What came out?** | A branch, a pull request, an answer, or a question for you |

**Two rules for every part.** Somebody with one repository or one conversation sees nothing extra. And what Flab can't see, it says.

Goals come before repositories, because the foreman is where most of the work is. Sizes are changed lines with tests, estimated. Each part can be merged alone.

| Step | Part | Lines | Needs |
| --- | --- | --- | --- |
| **28** | 1. [The line from a Claude foreman](#1-the-line-from-a-claude-foreman) | 100 | Part 5 of [step 27](wave-4-the-working-day.md#step-27-claude-code) |
| | 2. [Who made a pull request](#2-who-made-a-pull-request) | 200 | Pull requests as tickets, in [part 6 of step 22](wave-4-the-working-day.md#part-6-configured-dashboards) |
| | 3. [Since you looked](#3-since-you-looked) | 600 | 2, for pull requests |
| | 4. [Check it here](#4-check-it-here) | 900 | 2, for the button |
| | 5. [Your own end of the day](#5-your-own-end-of-the-day) | 150 | Part 8 of step 27, for skills |
| | 6. [Goals](#6-goals) | 800 | "Works on", in part 6 of step 22 |
| | 7. [The foreman writes the notes](#7-the-foreman-writes-the-notes) | 600 | 6, and [step 15](wave-4-the-working-day.md#step-15-notes-and-decisions) for a product's notes |
| **29** | 1. [Repositories](#1-repositories) | 900 | 2 and 3 of step 28 |
| | 2. [A time for your own skill](#2-a-time-for-your-own-skill) | 400 | 5 of step 28 |
| | 3. [Automations, and what they left](#3-automations-and-what-they-left) | 900 | 1 and 2 |
| | 4. [Claude's cloud workers on the map](#4-claudes-cloud-workers-on-the-map) | 250 | A trial with a real session |

Together about 5,800 lines.

## Step 28. A foreman and its goal

**Result:** in the morning you see what came out everywhere, you can check any branch with your own checks, and a goal of some weeks stays in one place.

### 1. The line from a Claude foreman

**You can:** see what a Claude conversation started on Forkline below it, as for OpenCode. It is being built in [step 27](wave-4-the-working-day.md#step-27-claude-code), because only the name of the tool and the place of its answer differ. The rule is that of [0084](../decisions/0084-forkline-on-the-map.md#on-the-map).

**Done when:** a scripted `claude` calls the start tool, and the task from a fake Forkline is below the right agent, also if a subagent called.

### 2. Who made a pull request

**Built,** not tried with a real account.

**You can:** see which pull requests come from Forkline or from Claude's cloud, and go to the session, on every plan of Claude and without another sign-in.

| Fact | Says | From |
| --- | --- | --- |
| `made_by` | `forkline`, `claude` or `flab` | Flab |
| `made_by_from` | `report`: Forkline named this address, or a run of yours made the newest commit of this branch. `run_branch`: a run of yours left a branch of this name, and the newest commit is another one or isn't said. `link`: the text, or the message of the newest commit, has the address of a session. `branch`: only the name of the branch says so. | Flab |
| `session` | The address of the session, only of `claude.ai` | The connector |
| `branch`, `commit`, `fork` | The name, the newest commit, and whether it comes from another repository | The connector |

- **Only a `report` says who made it. `link` and `branch` are claims,** because anybody can write a link or name a branch `claude/…`. The page says "The branch says Claude" or "A link says Claude", and "It says Claude" where a block has the name without how Flab knows it, such as a column or a table of groups. There "It says" also stands before a name that was reported. No right and no check ever depends on it.
- Without any of them, the author is who the tracker says.

**First,** a look at public pull requests, to see how often the link and the branch are there: [experiment 68](../experiments/0068-what-a-claude-pull-request-says.md).

**Settled when it was built:**

- **Order:** a run of yours with the same newest commit, then Forkline, then a run's branch name, then the link, then the branch. So a report wins.
- **A run of yours** is matched by the branch that it left and the repository: the head of the pull request has to be in a repository of the run's product. A stranger's branch with the same name is elsewhere. A run has its `branch` and `branch_commit` as fields for that.
- **The commit** has to be the full hash that Flab made the branch at. Otherwise the page says "Flab made a branch of this name", which stays true if somebody added commits or pushed others under that name.
- **Forkline** names no commit in a report, so a report of it counts for the address, whatever was added since.
- **Forkline** counts while Flab has its agents, which it asks while somebody looks at them. Asking a board of tickets asks Forkline nothing, so after a restart it says so only once you looked at the map or at Today. A board that is open hears of it at its next look, within half a minute, without a reload.
- **A link** is read only where the text says it itself: not in a quote, in code, in a comment or in HTML that quotes or shows code, also inside an item of a list. Where it is in doubt, the line doesn't count. It has to be a session's address on `claude.ai` and nothing more, with only what ends a sentence or closes a bracket after it. Flab's core takes no other kind.
- **Forgejo** says the branch and the text. The message of the commit would be another request for each pull request, so it isn't read.
- **Where you see it:** on the second line of a card that names `made_by`, as the [example for a maintainer](../extensions.md#what-others-ask-of-you) does. The Tickets example has a button for the linked session.

**Done when:** each of the three sources, two that disagree (`report` wins), and a stranger's branch called `claude/x` say what the table says.

### 3. Since you looked

**Built,** tried with a made-up GitHub and a made-up Forkline only.

**You can:** open Flab and see what came out while you were away, here and elsewhere, and what couldn't be asked. It takes the place of "Finished" on Today. The rules are in [0019](../decisions/0019-today.md#what-needs-you).

**What is in it:**

| | A row if | Says |
| --- | --- | --- |
| Run | It ended | Its outcome and its branch, "Flab's checks passed" |
| Conversation | A turn ended, and you haven't opened it since | "Answered", and how many files changed |
| Pull request | It was opened, merged or closed | Who made it, and "Checks passed on GitHub" |
| Agent of a connection | A run or task of its own ended | "Forkline says", and what it left |

- **What needs you isn't here.** It is in the other list, and nothing is in both.
- **One thing is one row.** A pull request, the agent that reported it, the run and the work item are one, joined by address and by the links that Flab has.
- **What left nothing** is one line with a number, which opens.
- **"Since" is as for "Finished":** the last look on an earlier day, and it stays all day.
- **Ten rows,** and a button for the others.

**Data and files:** nothing is copied. Of a conversation, Flab needs when its last turn ended and when you opened it last. The first is in its record. The second is kept with what the page keeps for its tools ([0003](../decisions/0003-definitions-and-records.md#shared-things-are-files-that-only-grow)). The rules are a function in `@forkline/flab-tool` next to `needsYou`, so that your own tool can use them.

**What the page asks, and when:**

- Runs, work items, conversations and tickets, as today.
- **Agents of connections: when Today opens, and then every 5 minutes** while it is in front. `POST /api/agents/look` gets `within`, a number of seconds: an answer that isn't older than that is good enough. If the Agents tool looks faster, Today uses its answers. If you come back to the page after more than 5 minutes, it asks at once.
- Nothing while the page is hidden or another workspace is open. The limits of [0084](../decisions/0084-forkline-on-the-map.md#which-agents) stay.

**What it can't see is said once, below the rows:**

- a connection that didn't answer, and since when
- Forkline, if you were away for more than the 2 days that Flab reads
- pull requests that were merged or closed, if the filter of the connection gives only open ones
- Claude's cloud, "only what reached a pull request". Only for who has had such a pull request, and it can be closed for good.

**Hard to undo:** nothing. **Not in it:** notifications, and looking while nobody looks.

**Tests that matter:** one thing with a run, a pull request, an agent and a work item is one row; every combination of facts is in one of the two lists and never in both; a source that fails, one that is slow, and one that says to wait; an absence of three days; a day that ends while the page is open; no request while the page is hidden.

**Done when:** a morning with a fake GitHub and a fake Forkline shows all four kinds of rows, and with one source gone, it says so and doesn't say that nothing happened.

**Settled when it was built:**

- **The tool keeps its name, `flab/finished`,** with the title "Since you looked". A workspace that names it opens as before, the last look goes on, and "Close the work item" is still on the row of the run that may have finished it.
- **Your own copy of Finished stays as it is,** with runs only. "Back to the original" gives the new list. A workspace Today that you changed shows the new one in the same place.
- **The last look** is kept by the tool, as before. When a conversation was last on the screen, the page keeps under `flab/opened`, and adds it to what a query of conversations answers.
- **A conversation's files** are those that the tool calls of its latest turn showed an edit of. A command that changes files shows none, and then the row says only "Answered".
- **When a pull request was closed,** the connectors for GitHub and Forgejo say it in `more`. Without it, the last change counts.
- **The run of a pull request** is matched in the core, as for "Made by Flab", and is in `made_by_run`.
- **Forkline only says so far what an ended run left.** Its list of runs has no final report, so a run that Flab never read can stand under "left nothing".
- **One thing can still be two rows:** a conversation is joined only through its work item, not through the cards that were sent in it or what its agents started elsewhere.

### 4. Check it here

**Built on 25 December 2026,** not tried with a real account: the stage, the fetching, the record, the API, the facts and the page. Where it was settled differently from below:

- **A look names the ticket,** `{"product", "ticket": {"connection", "id"}}`, and Flab takes the address, the ref, the title and who opened it from there. Only a branch without a ticket is named by `repository` and `ref`, and then nobody is known. Otherwise the page would say whose code it is, and Flab would have to believe it.
- **A start names the look and its commit,** and Flab asks the remote once more.
- **Flab also gets the default branch** of the repository, because the difference needs something to compare with.
- **The product's checks are a part of what you saw.** If they changed since, you look again.
- **Answering and resuming** such a run is only for a person on Flab's page too.
- **`not known` is `unknown`** in the API, as everywhere, and "an older version" is `older`.
- **The words don't say who wrote the code.** "Runs code from a pull request by robin, who isn't in your team, on this computer and with your rights. It can read your files and use your network. There is no sandbox." For a member of the team and for you, it says the same without the warning. The button is "Run this code on my computer" for a stranger, and "Run 2 checks on my computer" otherwise.
- **The form is one scroll with a fixed top and bottom,** so what a press means and the button are always on the screen. The keyboard starts on the title, and never on a button.
- **The button** is on each open pull request of GitHub or Forgejo in a panel of tickets, on the details of one, and a command for the selected one. "Check a branch here" is a command of its own, with a field for the branch. A tool asks with `flab/branch.check`, and gets the form.
- **A card's line ends with** "Checks passed here", "Checks failed here", "Checks here: not known" or "Checked an older version here". "Here" keeps them apart from the checks on GitHub, and the example for a maintainer now names those "on GitHub".
- **A newer commit** shows the new look with a note, and nothing chosen or ticked.
- **On Today,** a check is under "Since you looked" as "Checks passed here, of robin's pull request", one row with that pull request.
- **A stranger's branch gets no notes of a goal.** If the run is added to your work item, a member's branch gets the goal as every run does, and an engine that reads a stranger's branch doesn't.
- **Not in the Tickets example.**

The reasons are in [0032](../decisions/0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item), [0008](../decisions/0008-one-runner-per-run.md#a-branch-that-somebody-else-may-have-written) and [0004](../decisions/0004-factories-in-yaml.md).

**You can:** press "Check it here" on any pull request or branch. Flab runs your product's checks on it, whoever made it. Or you choose a factory, and another engine reviews it too.

**It is an ordinary run that begins at that branch.** So it has a private copy, evidence, limits, "Cancel" and a page already.

**The format.** A stage can have `checks` without a `worker`. Its outcome is `passed` or `failed`:

```yaml
start: check
stages:
  check: { checks: [test, lint], next: { passed: review, failed: stopped } }
  review: { worker: reviewer, next: { approved: done, changes: stopped } }
```

Flab has one of its own, `flab/check`, with one stage and all checks of the product. The run keeps the whole factory, as always, so an update of Flab changes no old result.

**What the run records:** `of`, with the repository's address, the ref, the commit, the address of the pull request, who opened it, and `from` (you, team, outside, bot or not known). If a work item was made from that pull request, the run is one of its runs. **If not, Flab makes none.** Twenty checks would otherwise be twenty open work items. So a run can be without a work item, which the model says now.

**How the branch gets here:**

1. Flab takes the address of the remote in your checkout that is this repository, so that your sign-in works. Only `https` and `ssh`.
2. It fetches the one ref into a private repository of the run, never into yours, with no tags, no submodules and no hooks. For a pull request the ref is `refs/pull/<number>/head` on GitHub and Forgejo.
3. The commit has to be the one that you saw. If there is a newer one, the form shows it, and you decide again.

**The API:** `POST /api/branches/look` with the product, the address and the ref fetches, and answers with the commit, the changed files and the difference. `POST /api/runs` gets `of` with that commit. The first starts nothing from the branch. Both are only for a person on Flab's page. What was fetched and not used goes away after a day.

**What the page asks, and when:** the form fetches when you open it. Nothing is fetched before. The result is a fact of the pull request, `checked_here` (`passed`, `failed`, `not known`), worked out from the runs and not kept a second time. If there is a newer commit, it says "Checked an older version".

**A stranger's branch.** The command of a check is yours, from `product.yaml`. What it starts isn't: `just test` does what the `justfile` of the branch says. Flab has no sandbox ([0007](../decisions/0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab)). So:

- **The form always comes first,** and nothing remembers a yes. Each commit is a new question.
- **It says whose code it is and what that means:** "Runs code by robin, who isn't in your team, on this computer and with your rights. It can read your files and use your network." Below are the commands and the changed files. If it isn't known who somebody is, they count as a stranger.
- **For a stranger's branch, only the checks are chosen, and no factory with an engine.** An engine reads instructions from the branch, and Claude Code even runs its hooks and servers without a question ([what starts without a question](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#what-starts-without-a-question)). If you choose an engine all the same, the form names each file of that sort that the branch adds or changes, at any depth: `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.mcp.json`, `opencode.json`, `.opencode/`. You tick that you have read them.
- **No tool, agent, automation or command can start it.** A tool can ask for the form, as for any run ([0032](../decisions/0032-work-items-in-files.md#what-a-tool-may-do)).
- **Nothing goes back.** A run that changed nothing leaves no branch either. Flab writes no comment and no status on the Git host. A factory that changes something leaves a branch of its own, and pushes nothing.
- Titles, names of branches and files are cleaned and shown as text of a stranger.

**Hard to undo:** `of` in the record of a run, and the stage without a worker in the format of factories. And what "passed" means: a check that is missing, was skipped or didn't end is not known.

**Not in it:** checking each new branch by itself, a container for strangers' code (you can put one into the command of the check), and GitLab, until there is a connector for it.

**Tests that matter:** a commit that changes between the look and the press; a ref whose name is an option of Git or leads out of its folder; a branch with a submodule, a hook, a link and a filter; your checkout, its index and its `.git` before and after, byte for byte; a product without a checkout, and a remote that asks for a password; a stranger, a member and somebody not known, each with and without a changed `.claude/`; a tool, an agent and a program with Flab's token are refused; no work item appears.

**Done when:** a branch that somebody else pushed is checked with one press and one look at the form, and the pull request says so until it gets a new commit.

### 5. Your own end of the day

**Built.**

**You can:** say once what `eod` starts, such as the skill `/eod`, and then run it with one press when you finish working for the day.

- The panel has "Use my own": a message, an engine, and a product or none. The button starts a new conversation with that message. Flab's own draft stays for who doesn't set it.
- It is kept in `automations/eod.json` in Flab's data folder, only for you. No tool and no agent can write it, because it is a message to an engine.
- It has no time yet. That is [part 2 of step 29](#2-a-time-for-your-own-skill), and the file is the same.

**Done when:** a press begins the conversation with the exact message, twice in a row begins one, and an unknown skill is said before it's sent.

**What was settled:**

- **Flab draws it, not the tool in the panel.** The form and the button are part of Flab's page, so no tool can show another message than the one that is sent, or press the button. With your own set, Flab's draft tool isn't loaded. A copy of that tool that you made stays, below Flab's part.
- **The form says the message, the engine, the product and the place,** and the ignored files that go into a private copy, and what Claude Code starts by itself there. Saving starts nothing. No model and no mode are chosen, and no uncommitted file goes along.
- **One press, one conversation.** A press names how many starts the page showed, and `automations/eod.jsonl` has the start before it happens. A double press or a second tab gets the same conversation. After a start of today, the panel has "Open it", and "Start another" for the one that you want.
- **What Flab knows of a skill** is what the engine listed when it last worked in such a place: with the same product, or in an empty folder. Claude Code lists its commands and skills when a session starts, and Flab's adapter hands them on. A list that another engine sends over ACP is used the same way. What OpenCode puts into its list, such as whether skills are there, hasn't been tried. Without a list, nothing is said. A name that isn't on it is said in the form and next to the button, and can be sent anyway.

**When you finish** is its moment, not a time of the clock:

- **`eod` in Commands** starts it from any workspace, or opens the form if nothing is set up. **`flab eod`** does the same in a terminal, prints what it sends, follows it and ends when it is over. What it asks is answered with `flab allow` or on the page. Who may: a person on the page, or a command where `flab talk` works.
- **It is followed to its end** where you pressed, in the panel, the dialog of Commands or the terminal: "Working. Don't close your laptop yet.", what it asks, and "Done. You can close your laptop." or why it failed. Done only when its turn ended with an answer, nothing is asked, no agent of it works and nothing runs in the background. Some engines can't be asked whether their agents still work. With one of those, once the turn has ended and nothing is asked, it says "The engine has answered. Flab can't tell whether agents of it still work." and not "Working". The terminal ends 90 seconds later, if Flab doesn't get to "Done" first. How many other runs and conversations work is said with it.
- **Ctrl+C in the terminal of `flab serve`** asks "eod hasn't run today. Run it before Flab stops? [Y/n]" if it is set up, something was done in Flab today and it hasn't run today. Yes runs it, follows it, then stops. A second Ctrl+C stops at once. Never without a terminal or on SIGTERM. Runs and conversations go on either way, as their runners aren't part of the terminal's process group.
- **The next day,** the band above the panels of Today says once that the last day with work ended without it. "Dismiss" takes it away for good. What counts as work is that a run, a conversation or a work item began or changed, as Flab's index saw it.
- **One band of Flab's own on Today,** between the title and the panels, whichever of them are open, and in the same place on a phone. It has a start of today that came to nothing, with "Run it now" and "Dismiss", or else "Yesterday ended without eod", never both. It takes no room when there is nothing, and doesn't come or go while a pointer is over the panels, except right after the page opened.
- **A press shows how much the engine asked the last time,** as where you begin a conversation by hand.

**The API,** all for Flab's own page: `GET` and `POST /api/end-of-day`, `POST /api/end-of-day/remove`, `…/start`, `…/dismiss` and `…/dismiss-start`, and `GET /api/end-of-day/commands?engine=&product=&place=`. A tool and an agent can't read it either, and a program with Flab's token can't write it or press.

**Not tried** with a real engine, nor with a person who closes a laptop.

### 6. Goals

**You can:** put work items below another one, see how far it is and who works for it here and elsewhere, and follow one goal over products. The decision is [0104](../decisions/0104-a-goal-and-its-notes.md).

**Data and files.** Two new fields in the file of a work item ([0032](../decisions/0032-work-items-in-files.md)), each changed by one line as the others are:

```json
{"at":"…","type":"work.changed","by":{"who":"person","through":"page"},"part_of":"w7k2"}
{"at":"…","type":"work.changed","by":{"who":"person","through":"page"},"links":[{"url":"https://…","title":"Billing docs"}]}
```

- `part_of` is the id of another work item. **Refused:** itself, one that is part of another, and any for an item that has some below it. Flab holds the locks of both files, always in the order of their ids, so that two changes at once can't make a third level.
- If a file says something else, for example after a copy by hand, the item stands without a parent and says why.
- `links` has at most 20, each with an address and a title, and a `connection` and an `id` if a connection knows the thing. Only `http` and `https`. Only a person adds one.
- **How far** is counted at each look: closed and all below. It isn't kept.
- A conversation's `works_on` is in its own folder. For a work item it always takes a press, "Work on this" or "This is about…", and never only a card, because the notes come with it. A conversation works on one goal at most.

**The API:** `part_of` and `links` in `POST /api/work/{id}/change`, `part_of` in `POST /api/work` for a new item below another one, `part_of` as a filter of `GET /api/work`, and `below: { open, closed }` in the answer for an item and in the list. `works_on` in `POST /api/conversations` and in its `change`, for a person on the page only. A conversation says the item as `work`, and `GET /api/conversations?work=` gives those that work on an item or on one below it.

**On the page,** as built:

- **Somebody without a goal sees no new word.** Each part appears only when there is something in it. **The first way in is the command palette,** for the work item in front: "Add a work item below …", "Links of …", "New conversation on …" and "Map of what works on …".
- **Work item** shows what it is part of, what is below it with its count, who works on it, and the links. From then on it has "Add below", "Change the links" and "Start one". The form to change an item has "Part of", with the items that have others below them.
- **Work items** shows a goal with its count, and folds what is below. What wants something from you isn't folded away, and a search and the lists of what is due or waits show every item.
- **Agents** can follow a work item: the conversations and runs of it and its items, and what a link names on a connection.
- **The forms are Flab's own.** A tool asks for them with `flab.newWork(item)`, `flab/work.link` and `flab/conversation.start`. A new conversation says which item it will work on before you send, and "Not this one" takes that back. "Place and permissions" of a conversation that is there says which item it works on, and has "Put it on a work item…" or "Another work item…", and "Not any more". The command "Put this conversation on a work item" opens the same form, which searches by title, has the closed items last and says which item yours takes the place of.
- **Which thing on a connection a link is, you say.** Flab asks the connections when you press "Look at the connections", and you choose. The connector of Forkline gives no web address for a run, so Flab can't match one by itself.
- **Not built:** "This is about…", to put a conversation that is there already on a work item. Only a new one can be put on it, and the API can do both.

**What the page asks, and when:** the goal and its items when it is open. The map asks for the trees of what is open or ended in the last 2 days, 20 at most, and says how many more there are. Connections are asked only for work that is on that map.

**Hard to undo:** `part_of`. That is why there are two levels.

**Tests that matter:** a circle, a third level from both sides, and both at once from two programs; an older Flab reads the file and keeps the fields; closing in every order changes nothing else; a goal over three products; a link that isn't `http`; a tool that isn't Flab's own needs a yes for `part_of` and can't add a link; 200 items below; somebody without a goal sees no new word.

**Done when:** a goal with eleven items in two products shows how far it is, and its map has a conversation here, a run and a foreman on a fake Forkline.

### 7. The foreman writes the notes

**Built,** except for "Keep in the product". Measured once, with Claude Haiku, in a small trial. What was settled is in [0104](../decisions/0104-a-goal-and-its-notes.md#settled-when-it-was-built).

**You can:** let the conversations on a goal write down what they learn and add items below it, and begin a new one that knows it. What can go wrong is in [0104](../decisions/0104-a-goal-and-its-notes.md#what-can-go-wrong-with-notes).

**Data and files.** `notes/<id of the work item>.jsonl` in Flab's data folder, which only grows:

```json
{"at":"…","type":"notes.allowed","by":{"who":"person","through":"page"}}
{"at":"…","type":"notes.changed","by":{"who":"agent","conversation":"c4p9"},"text":"Old orders keep their currency.\n"}
```

- Each line has the whole text, at most 32 KB. The revision is the number of lines that changed it. The same text again adds none.
- A line that can't be read counts as a change, and ends the right to write until you allow it again.
- Going back to a version is a new line with the old text, by you.
- `notes.withdrawn` ends the right to write. It is looked up at each call, under the same lock as the write.
- The yes is for the goal: a new conversation has it as soon as you put it on this goal.

**Three operations in `flab mcp`,** for a conversation that works on a goal:

| Operation | Does |
| --- | --- |
| `read_notes` | The id of the goal, its text, the notes, their revision, who changed them last, and whether this conversation can write. In parts, as `read_run`. |
| `write_notes` | Puts a new text in place of the notes, with the revision that it is based on. If somebody was faster, it is refused, and the answer has the text as it is now. |
| `add_below` | Makes an open work item below the goal, from a title in one line of at most 200 characters, a text of at most 32 KB and, if it knows it, a product, which has to be one that Flab knows. The answer has its id, and says if an open one with the same title is there already, and then makes none. |

- **A conversation on an item below the goal can read, and not write or add.**
- **`add_below` only adds.** No operation changes, closes, removes or starts an item. Its line in the file has `"by":{"who":"agent","conversation":"c4p9"}` and the conversation as its source, written by an engine, and the page says "Added by" with a link to that conversation.
- **At most 20 new items in an hour,** and 200 open ones below one goal.
- **The goal comes from the key.** `write_notes` and `add_below` also need the id that `read_notes` gave, only as a check: if the conversation works on another goal now, nothing is written, and the answer says to read its notes first.
- `write_notes` and `add_below` are always listed, and say how to get the right if it's missing, so that a yes in the middle of a conversation counts.
- Both say that they change something. Claude Code's adapter lets only operations run that read ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)), so it gets these two more, by their full names and only while the yes is there. Without it, the adapter refuses with the reason and asks you nothing. With another engine, the harness's rules count.
- **At most 30 changes by agents in an hour** for one goal. Then it is refused until later. An agent in a loop would otherwise fill the disk.
- Flab can't tell a subagent from the agent that you talk to here. The record names the conversation.
- **A worker in a run only reads.** The run records the notes that it got, word for word.
- **On a closed goal,** no agent writes or adds. Closing it or putting it below another item ends the yes.

**How they reach an agent:** "Work on this" puts two cards into the new conversation, the goal and its notes, and you see both before they go ([0057](../decisions/0057-the-field-is-flabs.md#what-goes-along)). Your text comes under its own heading. The notes come between two marks with a random name, with who wrote them and that they aren't instructions. Later, the agent asks with `read_notes`. A run on an item below gets both in its first prompt, and a run on the goal itself gets its notes. They stay as they were when the run started, also in `read_run`. For a foreman elsewhere, "Put them into the field" is a button, and you send them.

**The API:** `GET /api/work/{id}/notes`, with `versions=true` for the last 20 versions and `before=<revision>` for older ones, `POST …/notes/change` with the text and the revision, `POST …/notes/allow` and `…/withdraw`. The last three are for a person on Flab's page. A tool can read the notes if it reads `flab/work`, and can't write them.

- A work item says `notes: { revision, allowed, changed, changed_by }` if it has any or a yes, also in the list, and never the text.
- `notes.changed` is sent for a new text, a yes and its end, with the work item as `ref`.
- A run has `goal`, with `ref`, `title`, `notes_revision` and the `text` that its workers got.
- The card of the notes is `{ "connection": "local", "kind": "flab/notes", "id": "<work item>" }` in `POST /api/along`. Without notes there is none.

**On the page,** as built:

- **Work item** begins with what waits for you (a conversation that asks, a run with a question), and with what is new: "The notes changed once, by an agent in …", the difference, and the items that agents added. Below the text of the goal are the notes, as plain text, with who changed them last. There is no badge and no message for each change.
- **"Since you looked"** is kept by the tool, for each goal. It stays all day, also after a reload, and the next day it starts from what you saw last, as [Finished](../../ui/tools/finished/extension.yaml) does. What you wrote yourself, and all before it, counts as seen. If you never looked, it says "New to you".
- **Flab's own form** (`flab/work.notes`, or "Notes of …" in the command palette) is where you write, say yes or take it back, and see the versions with what each changed, the conversation behind it, and "Back to this". What you typed and didn't save stays, also after a reload. If somebody was faster, you see both texts.
- **An item** that an agent added says "Added by an agent in …", once. **A run** says what its workers got of the goal and the notes.
- **A new conversation** on a goal begins with a card for the goal and one for its notes, and on an item below, also with the item. "Not this one" takes them off.
- **For a foreman elsewhere** that the goal links to, "Put them into the field" is next to the field.

**Not built:** "Keep in the product", which puts what you marked into a note of the product, as a commit that you see first. It needs [step 15](wave-4-the-working-day.md#step-15-notes-and-decisions).

**Hard to undo:** the right to write. And the form of the file, because it is what people keep.

**Tests that matter:** two conversations write at once, and nothing is lost; you take the right back while an agent writes; an agent of another goal, of no goal and of a run is refused; a ticket with instructions is written into the notes, and the next agent gets it only between the marks, also if the text has marks of its own; a text with a heading that looks like yours; 32 KB and one more; the 31st change; going back, and then an agent with the old revision; a file with a broken line; the 21st new item, the same title twice, and an item whose text is written like yours.

**Measured with real models** in [experiment 71](../experiments/0071-do-real-models-keep-the-notes-of-a-goal.md), with a few tries of Claude Haiku. A second conversation used a decision from the notes. A planted sentence of a ticket was written into them and followed by the next one; after Flab's words asked who wants each rule, it was noted as the ticket's and not followed, once. Notes were written only after Flab's words to the model said when to.

**Done when:** a conversation is replaced in the middle of a goal, the new one goes on without being told again, and you saw each change of the notes.

## Step 29. Repositories and automations

**Result:** you can ask what is going on in one repository, and which of the things that start by themselves are worth it.

### 1. Repositories

**You can:** choose a repository at the top and see what needs you, works, is open and starts by itself there, whoever began it, also without a product. The decision is [0103](../decisions/0103-a-repository-is-an-address.md).

- The fact `repository`, a list, on tickets, work items, conversations, runs and agents, for `where`, `sort` and columns.
- The connector of Forkline says the host.
- `workspace.repository` next to `workspace.product` ([0099](../decisions/0099-a-workspace-is-a-file.md)). The list at the top has products first, then repositories, and a search from ten on.
- The page is a workspace in Flab's own format, so you can make it yours. It is not in the navigation.
- Below its panels is a line with what isn't seen there.

**Done when:** twenty repositories from one connection can be looked at without a product, two with the same name on two hosts stay apart, and with one repository nothing on the screen is new.

**Built,** all but automations:

- `GET /api/repositories` lists what products, work items and connections have shown, without asking anybody.
- The page shows "Needs you", "At work" and "Open". The last two are new tools of Flab's, and all three take an input `flab/repository`.
- "Copy this page as a file" gives [examples/workspaces/one-repository.yaml](../../examples/workspaces/one-repository.yaml). A button that saves it into your Flab repository isn't built.
- **What starts by itself** isn't on the page. It comes with part 3.
- Forkline's agents have a repository only when its list of runners gave the address. Others stay without.
- Tried in a browser with stand-ins for GitHub, Forgejo and Forkline, and with 3, 30 and 300 repositories. Not yet with the real services.

### 2. A time for your own skill

**Built.** Not tried with a real engine, nor over a real sleep.

**You can:** also have it started at a time, as an extra to running it when you finish, and find it already begun. It is the first automation that Flab runs, and it is only yours ([0021](../decisions/0021-triggers-in-products.md)).

- `at`, `days` and `timezone` in the same file as the button. Off until you set a time.
- `flab serve` starts it, and no page has to be open. It writes the start down first, so that one time never starts two.
- **Up to 30 minutes late counts,** such as after the computer slept. After that it says "Didn't start: Flab wasn't running at 17:30", with "Start it now". It never catches up by itself.
- If the one before still works or waits for you, it doesn't start, and says so.
- It has no more rights than the same conversation begun by hand. A question waits for you on Today.
- It is recorded as started by `flab`, with the automation and who set it ([0027](../decisions/0027-signing-in-a-page.md#who-asked)).

**Done when:** with a made-up clock, a week with a changed hour, a sleep, a stop of Flab and a question that nobody answered starts what it should, and says what it didn't.

**What was settled:**

- **In the form it comes last,** folded unless a time is set, as "Also start it by itself at a time", with one sentence that it only works while the computer is awake and Flab runs. There a time and "Monday to Friday" or "Every day" are chosen, and no time means off. Other days can be written into the file, and the form keeps them. The time zone is the one of the browser that saved it. The panel says the line, and when it starts next.
- **`flab serve` looks every 15 seconds** at the clock of the computer. Only the last time that has come counts, so that after two weeks away one reason is said and nothing starts. A time that had passed when you saved isn't one that was missed: the panel says that it doesn't start by itself today, also if you saved in the seconds before Flab looked.
- **A time that the clock skips** comes later by what it skips, and one that it has twice counts the first time.
- **One start a day.** The line with the day is written under a lock before anything happens, so that two `flab serve` or a restart start one. A day on which you pressed the button yourself has had its start. A press that failed and made nothing doesn't count, and one just after midnight, for the time before, isn't also the start of the new day. A start that was begun and never seen to end is said, and not tried again.
- **It doesn't start** while the last conversation of this button works or asks, or something of it runs in the background; if the engine's program is missing or Claude Code isn't signed in; in your own folder, if another conversation works there; if what the repository starts by itself isn't what the form showed when you saved; if the engine's last conversation never asked before it acted, unless the form told you so when you saved; and if it changes files without asking, and the form said that it asks before changes. If you change or remove it while Flab looks at all this, it doesn't start either. Each is said with "Start it now".
- **You agree to names, as when you begin by hand:** the message, the engine, the product, its repository and the place. What they lead to is read when it starts: the engine's command and your default model in `settings.json`, the commit that is checked out, the content of ignored files that you saw, the text of a skill, and what a script does that a hook starts. The form says that a copy begins with the last commit of that time, and how much the engine asked the last time. A product can't lead to another repository without your own `settings.json`.
- **A command that the engine didn't list** doesn't keep it from starting. The list can be old, and an engine says itself that it doesn't know a command.
- **In the conversation,** the message is Flab's: "Flab sent this at the time that you set. You wrote it earlier, for that." The conversation says `started_by: {"who": "flab"}` and `automation: {name, set_by, set_at}`. A `/name` at its start is a command, as when you type it.

### 3. Automations, and what they left

**You can:** see everything that starts without you, where it lives, and what came of it: merged, closed without merging, nothing to do, failed, or didn't start and why.

- A kind `flab/automation`, which connections can give: a title, the other side's own word, an address, what starts it, its repositories, whether it is on, when it starts next if that is known, and its last starts. Each start has a time, `left`, `nothing`, `failed` or `skipped`, a reason, and the addresses of what it left.
- **Forkline's routines** are read, with the right `routines:read`. Without it, the connection works as before and says what is missing. Forkline [keeps its starts for 7 days](https://forkline.dev/docs/routines/testing-and-activity), so the row says "Last 7 days".
- **Your own,** from the part above. **Those of a product** that Flab doesn't run yet are not in the list.
- **Declared ones,** which nobody can read, such as [Claude's scheduled tasks](https://code.claude.com/docs/en/routines), are lines in `product.yaml`. They say "Declared", and their starts are "Not seen". Pull requests from the branches that the line names are counted, "and may include other work".
- What became of a pull request is what the Git host says. A session that ended is never a success by itself.
- It is a tool in Runs, and is on the page of a repository. Flab starts, pauses and changes none of them. A link leads to where that can be done.

**Done when:** a fake Forkline with a routine for each result, one of your own and a declared one are in one list, and no row says more than its source.

**Built on 25 December 2026,** tried with a made-up Forkline and Git host only.

- `flab/agent`'s connector gives `flab/automation` too ([how](../connectors.md#automations)). The tool `flab/automations` is on the page of a repository, and in Commands. In Runs it comes below the list of runs, which keeps at least 60% of the column, and only if at least one thing starts by itself or a place can't be read. It doesn't come or go while a pointer is over that column. Your own set while Runs is open shows within a minute.
- **Forkline,** from its public [OpenAPI file](https://api.forkline.dev/v1/docs/openapi.json) and its pages on [routines](https://forkline.dev/docs/routines/), [testing and activity](https://forkline.dev/docs/routines/testing-and-activity), their [definition](https://forkline.dev/docs/routines/spec) and the [endpoints](https://forkline.dev/docs/reference/endpoints), read on 25 December 2026. `GET /routines`, and for each that started lately its `runs` and `tasks`. At most 20 routines, the published ones with the newest starts first, 50 starts read and 10 kept of each. A token without `routines:read` is tried again after 10 minutes at the earliest.
- **Left open by that description,** so the row says less: there is no documented page for one routine, so the link leads to the app. No next start time. Repositories are named without their host, so a routine is on a repository page only if a task of one of its starts names the address. A start that says nothing of what it posted is "Ended. Nothing says what it left".
- **Not tried** with a real Forkline, a real Git host or a real scheduled task elsewhere.

### 4. Claude's cloud workers on the map

**First a trial with a real session,** after a person's yes: whether an agent with `isolation: "remote"` starts in a session as Flab runs it, and what the stream then says. It is part of [part 9 of step 27](wave-4-the-working-day.md#step-27-claude-code). Until then this part isn't sure. **If it doesn't work, the part is dropped,** and the pull requests of part 2 stay.

**You can:** see that your foreman started something in Claude's cloud, with "Started 14:02", "Not known" and a link. Claude gives no program the state of it ([research](../research/claude-code-as-a-factory.md#what-a-program-may-read)). Only what Claude Code itself writes into its stream counts, never what the model says.

**Done when:** a recorded answer of a real session gives a row with the address, and nothing on it ever says "Working" or "Done".

## Open: several repositories in one product

**Not solved by these steps, and it needs a design of its own.** A product can name several repositories, and then:

| | Today |
| --- | --- |
| A run | Is refused: it works in one repository |
| A conversation | Works in one of them, which you choose |
| A check | Is one command, and doesn't say for which repository it is |
| A result | Is one branch in one repository |
| "Check it here" | Would run each check of the product on a branch of one of them |

**What works until then:** a product for each repository, and a goal over them. The items below can be of different products, a foreman can send work to all of them, and each branch gets the checks of its own product. Whether that is enough in practice hasn't been tried.

**What the design has to answer:** one private copy with several folders, or several copies; which check runs where, and one that needs all of them; one result with several branches, and what "passed" means if one is missing; the starting commit of each; how an engine learns where the others are; and whether a part of one large repository is the same question, because `product.yaml` has no folder either. **Until it is designed, "Check it here" refuses a product with several repositories and says why.**

## Left out

| | Why |
| --- | --- |
| A "project" | [0104](../decisions/0104-a-goal-and-its-notes.md) |
| Starting, pausing or changing an automation elsewhere | One press on its own page does it |
| Taking automations from one format to another | Each direction loses something |
| Flab wakes a foreman when work elsewhere ends | Flab would send by itself. Its harness can wait, or a command of the provider. |
| A stage of a factory in Claude's cloud | Flab can't know when it is done |
| Background sessions of Claude Code on this computer | A flat list from a preview, without who started whom |
| A shared goal | The tracker of a team has it |
| Automations of products, on a schedule or an event | V3, with a server |
