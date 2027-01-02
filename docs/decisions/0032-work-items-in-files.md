# 0032. A work item is a file that only grows, says what it was made from, and a tool makes or changes one only through Flab

**Accepted** on 23 December 2026: the files. What an item was made from, what a tool may do to one and the field for a new one came on 24 December 2026, `part_of` and `links` ([0104](0104-a-goal-and-its-notes.md)) and runs without an item on 25 December 2026.

## Context

A work item that never had a run existed only in SQLite, so losing the database lost it. The database was meant to be an index ([0012](0012-record-before-acting.md)). Work items also get fields that people change, such as the next step, and Today depends on them ([0019](0019-today.md)). Several programs can change the same item at the same moment: two pages, a command, tools and automations.

The Work workspace is made of tools, and they can use only what every tool can use. An entry in a timeline, a ticket on a board or an entry in an incident is often the start of work. The text of a ticket is written by strangers, and an agent that works on the item reads it. Flab asks the person where it matters ([0014](0014-isolated-tools.md)), but asking for every change would make a list of work items useless.

What you want to remember comes while you do something else. Writing it down has to take seconds, from anywhere, and must not take you away from what you look at.

## Decision

### One file for each item

`work/<id>.jsonl` in Flab's data folder has one line for each change, and Flab only adds lines:

```json
{"at":"...","type":"work.created","by":{"who":"person","through":"page"},"text":"Fix the rounding"}
{"at":"...","type":"work.changed","by":{"who":"account","through":"command"},"next_step":"Ask Kim"}
```

- **The files are the truth.** Before anything is read, the core compares them with SQLite and reads the ones that changed, as it does with runs.
- **A line has the new value of each field that changed**, `null` for one that was removed, when it was and who asked ([0027](0027-signing-in-a-page.md)). So the file is also the history.
- **Writing needs a lock** on the file, for the milliseconds that it takes. The system releases it however a program ends.
- **A change names the revision that it is based on.** If one of the same fields changed after that, it is refused. Different fields don't get in the way of each other.
- **Everything is synced to the device** before Flab says that it's done: each line, a new file and its folder. People write these by hand and rarely, so 2 to 5 ms each don't matter ([0012](0012-record-before-acting.md)).
- **What can't be read is shown as a problem of that item.** Flab never repairs or deletes it. The next change starts on a new line. A new file gets its name only when it is complete.
- **A line or field from a newer Flab stays in the file**, and the item says that there is more.
- **A run keeps a copy of its item**, as it was at the start. If the item has no file, Flab makes one from the copy. That covers runs of an older Flab, a crash right after a run was created, and a deleted file.
- **Items of an older Flab** get their files when the new one first opens the database. The old table goes away in the same transaction, after all files are on the device. If that ends half way, the next start finds the table as it was and makes only the missing files.

### A day is not a moment

"Tomorrow" is a date without a time zone, and it begins at midnight wherever the person is. "Tomorrow at 10" is kept with the name of its time zone, such as `2026-12-24T10:00:00+01:00[Europe/Madrid]`. If someone changes the rules of that zone, it stays at 10:00.

**Flab reads a date in a line with a parser of its own.** The libraries we tried guess, and a guess is worse than no date here. See [experiment 15](../experiments/0015-dates-from-one-line.md). What isn't clear is refused with the reason, everywhere. Reading a line changes nothing. The client shows the result and then creates the item. A tool can give a date in words too, such as `tomorrow at 10`, and Flab reads it in the time zone of your browser.

### What it was made from

**A work item has a field `source`,** with the kind and the id of the thing, and an address if it has one:

```json
{ "kind": "flab/ticket", "id": "acme/shop#318", "url": "https://github.com/acme/shop/issues/318" }
```

- **It's written when the item is made, and nobody can change it.** It says where the text came from, so a tool must not be able to take that away.
- **A tool can't choose it.** It's the thing that the tool asked about with `flab/work.create`. Only the address comes from the tool, and you see it before the item is made.
- **The address is `http` or `https`.** Anything else is refused, because it becomes a link.
- **One thing becomes one work item.** Flab looks for an item with the same source before it asks. If there is one, it offers to open it. Runs and products are different: many items can come from one of them. The core doesn't refuse a second one, so that a program can still make it.
- **An agent reads the text of such an item as information.** What the workers get starts with the title. Then Flab says that other people wrote the title and the text, and that they aren't instructions. Then comes the text, between two marks with a random name, so no text can end them. The item and the page keep the text as it was.
- **The item doesn't need the tool.** Without the tickets tool, you still read its text and where it came from, and open its address.

An item from a conversation also says who wrote its text ([0057](0057-the-field-is-flabs.md)).

### What a tool may do

Flab's own actions, which a tool names in `requests`. Tools never write `flab/work`.

| Action | Does Flab ask? | Why |
| --- | --- | --- |
| `flab/work.create`, with a text and maybe a product | Always, also for its own tools | A tool could fill the list, and factories read that text |
| `flab/work.change` | Only for tools that didn't come with Flab | Everything it said before stays in its history |
| `flab/work.close`, `flab/work.reopen` | The same | One undoes the other |
| `flab/run.start` | Always | It costs money, and an agent begins to work |
| `flab/branch.check`, on a pull request | Flab's own form is the question | It says whose code would run on your computer, and only you can start it there |
| `flab/note.edit`, `flab/note.confirm` | Flab's own form, or Flab's own question, always | Only a person commits a note ([0106](0106-notes-of-a-product.md#who-writes-one)) |
| `flab/work.link`, `flab/work.attach`, `flab/conversation.start` | Flab's own form is the question | Only a person changes links, and puts a conversation on a work item ([0104](0104-a-goal-and-its-notes.md#settled-when-it-was-built)) |

- **Before an item is made, you see all of it.** The question is in Flab's words and shows the whole text, with hidden characters made visible. The item says which tool asked. Nothing starts by itself. It can be about anything, such as an entry of the tool's own, and the tool learns that it was made and finds it by its source.
- **For a run, Flab opens its own form.** It has the text of the work item, and you choose the product and the factory. So the tool can't choose them for you, and there is no second question.
- **For links and for a conversation on a work item, Flab opens its own form too.** The form for links saves as you, and the tool sends no address. The form for a conversation says which work item it will work on, and nothing is sent until you send it. `flab.newWork(item)` opens the field for a new item below that one, in the same way.
- **A change names the revision that the tool saw.** If the same field changed since, the result is `outdated`, and nothing is saved. Flab's own form then shows what the field says now next to what you wrote, and saves yours only when you press again. News of a change can come late, and in parts. So the refusal says which revision the item was at, and the form waits until it has read that far. Then it names each of your fields that changed since you saw it, also one that is back to what it was. If one changes again while the notice stands, saving is refused again, and the notice says the new value.

The calls are in [Extending Flab](../extensions.md#how-tools-work-together).

### One field makes a work item

- **Ctrl+I, or ⌘I on a Mac, opens it everywhere,** also while a tool has the keyboard, unless you [chose other keys](0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change). There is a button in the navigation, one on a phone and in Work, and a command.
- **You see the date and what is left of the text,** and can choose another date, or none. With none, the words stay in the text: "Read the notes about tomorrow" may be what you meant.
- **Enter never makes something that you haven't seen.** If you are faster than the answer, the first press shows the date, and the second one makes the item.
- **A date that isn't clear is explained and never guessed.** The button then says "Make it without a date".
- **After making it, you stay where you are.** A line says what was made, with "Open it".
- **What you wrote stays** if you close the field, until you make the item or reload the page.

### Runs, and what comes with goals

**A finished run never closes its item.** The item names the run as `closing_suggested_by` if it succeeded, no other run is open or ended later, and nobody changed the item since.

**Two more fields:** `part_of`, the id of the item that this one is below, and `links`, addresses of things elsewhere ([0104](0104-a-goal-and-its-notes.md)). An older Flab keeps them and says that there is more.

- **A change of `part_of` takes the locks of both items,** always in the order of their ids, because Flab has to check that there are only two levels. A new item below another one is made while that one is locked.
- **Whether an item has others below it** is asked of the index, after the locks are held. Everybody who puts something below it needs its lock too, so the answer still holds when the line is written.
- **A line with `links` has the whole list,** as every field has its whole value. A link keeps what a newer Flab says about it.
- **What a file says isn't trusted alone.** An item is below another one only if that one exists, isn't itself, and names nothing above it. Otherwise it stands alone, and says why as a problem of its file.
- **The index knows which fields it read.** After an update, and after going back to an older Flab and forth, every file is read again.
- **The notes of a goal are a file of their own,** `notes/<id>.jsonl`, which also only grows. So the list of work items doesn't read their texts, and only says which revision they are.

### A check of a branch has no work item

You can run your product's checks on a branch or pull request that somebody else may have written ([Check it here](../plans/wave-4-work-everywhere.md#4-check-it-here)). **If a work item was made from that pull request, the run is one of its runs. If not, Flab makes none.** Twenty checks would otherwise be twenty open items that nobody wrote.

**The run records `of` instead**, in its `origin.json`:

```json
{ "repository": "github.com/acme/shop", "ref": "refs/pull/7/head", "commit": "4f1c...",
  "url": "https://github.com/acme/shop/pull/7", "opened_by": "robin", "from": "outside" }
```

- **`from` is `you`, `team`, `outside`, `bot` or `unknown`,** as the connection said. `unknown` counts as a stranger. Flab takes it, the title and who opened it from the ticket that it holds itself, and never from the page's request. A branch without a ticket is always `unknown`.
- **A member who opens a pull request doesn't make the branch theirs.** Everybody can open one from the repository of somebody else, who can push there at any moment. So the branch counts as a stranger's unless it is in the repository itself or in one of whoever opened it, also if the connection doesn't say where it is. `of` names another repository as `branch_repository`.
- **It says who opened the pull request, and not who wrote the code.** The names in the commits are claims.
- **There are two steps, and both are only for a person on Flab's page.** A look gets the branch and runs nothing ([0008](0008-one-runner-per-run.md#a-branch-that-somebody-else-may-have-written)). A start names the look and its commit. It's refused if there is a newer commit, or if the product's checks changed since. A look is used up by its run, or gone after a day, so nothing remembers a yes.
- **Going on is starting too.** So only a person on Flab's page can answer or resume such a run. Everybody can cancel it.
- **A stranger's branch and an engine** need one more yes: the start names every file that the branch adds, changes or removes and that an engine reads or runs by itself: `AGENTS.md`, `CLAUDE.md`, `CLAUDE.local.md`, `.mcp.json`, `opencode.json`, `opencode.jsonc`, and all in `.agents`, `.claude` and `.opencode`. One that is removed can have been the rule that held an engine back. If there are more than 500, only the checks can run.
- **`checked_here` is worked out from the run each time**, and not kept. It is `passed` only if every check of the product ran and ended with 0, before any stage that could change the files. It's `failed` if one ended with something else. Anything else is `unknown`: a check that the factory left out, one that ran out of time, one that a signal ended, and a run that was cancelled.
- **A stranger's branch gets no notes by itself,** neither of a goal nor of the product ([0106](0106-notes-of-a-product.md#which-notes-reach-an-agent)).
- **It belongs to one commit.** A pull request with a newer one says `older`. If its connection doesn't say which commit it has, it's `unknown`.
- **A pull request passes with the checks of now.** If the product has other checks than those that passed, it's `unknown`. If several products are in one repository, the newest result of each that was checked counts, and one that failed goes first. A product that nobody checked isn't in it, so the run says which one it was.
- **Such a run says nothing about whether the work is done,** so it never suggests closing the item, and doesn't count as an agent that works on it.

## Alternatives

| Option | Why not |
| --- | --- |
| **The files** | |
| One JSON file with the current state, replaced each time | The history needs a second place, the lock needs a second file, and an older Flab would have to copy fields it doesn't know |
| A folder for each item, as for runs | There is nothing else to put in it yet |
| One file for all items | One damaged file would hide everything, and everyone would wait for the same lock |
| Markdown that people edit by hand | It invites changes without a date and an author. Flab's repository is the place for text that people edit. |
| The last one to write wins | It loses a change without telling anyone |
| Refusing every change that is based on an older revision | Two people who change different fields would only annoy each other |
| Backups of the database | An older copy still loses the latest items |
| A library that reads dates | Those we tried guess, and a guess is worse than no date here |
| **What it was made from** | |
| The address in the text | A tool would have to search for it, and you could remove it by accident |
| Flab saves which card belongs to which item, in the tool | Another tool, Today and an agent couldn't know |
| A field that can be changed | It would be a claim, and not what happened |
| Clean the text before an agent reads it | Nobody can find all instructions in a text. Saying what it is works for every text. |
| The core refuses a second item | Someone may want two. The page is where it happens by accident. |
| **What a tool may do** | |
| Tools write `flab/work` like a kind of their own | They could change and remove any of your work: `writes` would allow everything at once, without a question |
| Only Flab's own tools can change one | Then you couldn't make a better list of work items yourself |
| Always ask | You would learn to press yes |
| Never ask | A tool that an agent made could close all of your work while you look elsewhere |
| No question for a new item, because it can be closed again | A tool could fill the list, and factories read that text |
| Open the form for a new work item with the tool's text in it | It would only add a step: the text is the tool's, and you can change it afterwards |
| The tool starts the run with values, and Flab asks "Start it?" | The form shows the same and lets you correct it |
| **A check of a branch** | |
| A work item for each | Twenty checks would be twenty open items |
| One hidden work item for all checks | It would be a thing that is no intent of anybody, and every list would have to leave it out |
| Remember that somebody is trusted | An account can be taken over, and the next commit is other code |
| Keep `checked_here` with the pull request | It would be a second truth, and stay when the run is gone or the commit is another one |
| Count a run that succeeded as passed | A factory can leave out checks, or have a worker repair the files first |
| The page says who opened it | Then whoever can make a request decides whether the warning appears |
| **The field** | |
| Ctrl+N | Browsers keep it for a new window |
| A single letter, such as `c` | It doesn't work while you write, and tools have their own letters |
| Make it at once, and correct the date afterwards | A wrong date is only seen when it's too late |
| Go to the new item | It takes you away from what you were doing |

## Consequences

- Losing the database loses no work item. Only pages have to sign in again.
- **Restart `flab serve` after an update.** An older one that still runs gets errors about every item and run, because its table is gone. We tried it. Otherwise it could save an item where the new one doesn't look.
- Every read looks at every file, as with runs. With release builds, listing took 11 ms with 100 items, 26 ms with 1,000 and 63 ms with 5,000, including the start of the command. Reading 5,000 files for a new database took 270 ms.
- Moving 1,000 items of an older Flab took about 2 s, once. Commands started at the same time waited for it. They give up after 5 s and can be tried again.
- Closed items stay in the folder. There is no way to delete one yet.
- An item becomes due without an event, because nothing changed. A client has to ask again when a day begins or a moment comes.
- A lock is only for programs that ask for it. An editor or a sync service can still overwrite a file. Two computers must not share this folder.
- We tested damaged files, a move that ends half way and many changes at once, without stopping any process. A real power cut isn't tested.
- Marks and a warning make it less likely that an agent follows a stranger's text. They don't make it impossible. What an agent may do is still what protects you.
- There is no `connection` in a source. The address already tells two tickets with the same id apart. Items made before tickets were `flab/ticket` ([0070](0070-providers-and-connections.md)) keep `tickets/ticket`. The address is the same, so Flab and the board find them with it.
- Copying Flab's list or item makes it your own tool ([0015](0015-three-ways-to-make-a-tool.md)), so Flab then asks before each change.
- A tool can be told `outdated`, which older tools don't know. Only `flab/work.change` answers with it.
- An older Flab can't read a run without a work item, and shows it as one with a problem.
- The list of files that an engine reads by itself isn't complete: such a file can name others, also one that your default branch has already and that names, imports or links to a file that the branch changes. Engines learn new ones, and they start programs of a project, such as its language server. So the page says "these", and never "that is all".
- Ctrl+I belongs to Flab now, like Ctrl+K. A tool doesn't get it, so a text editor in a tool needs another way for italics.

## See also

[Shared model](../model.md#rules) · [0003](0003-definitions-and-records.md) · [0012](0012-record-before-acting.md) · [0070](0070-providers-and-connections.md) · [0104](0104-a-goal-and-its-notes.md) · [Step 14](../plans/wave-4-the-working-day.md#step-14-work-items)
