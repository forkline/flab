# 0106. A note of a product is a Markdown file in Git, a decision is one too, and Flab gives an agent the ones somebody chose or whose files the work names

**Accepted** on 25 December 2026. [Step 15](../plans/wave-4-the-working-day.md#step-15-notes-and-decisions) says what is built.

## Context

What you learn about a product ("we round once, at the total") has to reach whoever works on it next: a colleague, their agent, yours tomorrow. The [notes of a goal](0104-a-goal-and-its-notes.md) are yours and end with the goal. A repository's `AGENTS.md` is for rules.

**Which to use:** write a rule that every agent has to follow every time into the repository's `AGENTS.md`, which the engine reads by itself and takes as instructions. Write what you learned or decided into a note, which Flab gives to the agents whose work it is about, as information that they weigh.

## Decision

### The file

`products/<product>/notes/<name>.md` in the Flab repository. So it is [shared](0101-shared-and-yours.md), reviewed and undone with Git, and any editor can write one. A plain Markdown file is a note: every field is optional.

```markdown
---
title: Round once, at the total
about: [src/receipt.rs, src/tax/**]
from: [https://github.com/acme/shop/pull/7]
confirmed: { github.com/acme/shop: 4f1c2ab9d0e35c7a1b8f6e2d4c9a0b1e7f3d5a68 }
question: Where do we round?
options: [Each line, The total]
answer: The total
---

Rounding each line loses a cent on long receipts.
```

| Field | What it is | Limit |
| --- | --- | --- |
| `title` | Without one, the name is the title | One line, 120 characters |
| `about` | Paths or globs (`*`, `**`, `?`) in the product's repository, with case. A folder means all below it. With several repositories, an entry counts in each, or in one if it begins with its address and a `:` | 20 entries of 200 characters |
| `from` | Where it came from: `https` addresses, and commits as `github.com/acme/shop@<hash>`. Never an id of Flab's, which means nothing on another computer | 20 |
| `confirmed` | The commit of each repository at which somebody last said that the note is right. Flab writes it | |
| `question`, `options`, `answer` | **With a `question`, the note is a decision.** Without an `answer` it is still open | Question and answer 1,000 characters, 10 options |

The name is 1 to 64 letters, digits, `-` and `_`. The whole file is at most 20 KB, so that one note always fits on a card. A product has at most 500.

**An unknown field only warns.** `flab check` names it, and the note reaches agents without it. So a note from another editor, with `tags` or `aliases`, works, and an older Flab doesn't refuse a colleague's newer note.

**`flab check` refuses,** with the line: a known field with a wrong value or over its limit, `options` or `answer` without a `question`, a line that a Git conflict left, and characters that draw nothing or turn the text around (also the tags from U+E0000, and one that YAML spells out, such as `"\u202E"`), except what joins an emoji. It **warns** about the path of your home folder and about text that looks like a token, a private key or a password in an address. It can't find every secret. A note with a mistake is shown with it and goes to no agent.

A decision that was kept says what was decided. **It never allows anything:** Flab reads no permission and no promotion out of it.

### Which notes reach an agent

No score, and nothing that Flab guesses.

1. **In full:** the notes that a person put on the message, on the run or on the work item, of whatever product, then those with an `about` that matches a file that the work item names. A file is named if a word of the item's title or text is its whole path in the repository, at the commit where the work starts, also in backticks or with a line number after it. A bare file name isn't. For a check or a review of a branch that isn't a stranger's, the files that the branch changes count as named too.
2. **All others as a list** of name, title and `about`. `read_note` gives one.

| Limit | At most | What is beyond it |
| --- | --- | --- |
| In full | 64 KB. A note is whole or not there, in the order above, then by name | It is in the list, marked "didn't fit" |
| The list | 100 lines and 16 KB, by name | "And 40 more", and `read_note` without a name gives all, in parts |
| Put on one thing | 10 | Refused |

- **Agents get what is committed,** read from the last commit of the Flab repository. What you changed by hand counts once it is committed, and the page says so.
- **A run gets them once, when it starts,** and keeps the commit and the text word for word, as with the goal. Every stage and `read_note` answer from that commit. The form for a run shows them before, and you can take one off. That one is in the list instead, and keeps its room, so that nothing else goes in full that you didn't see. **If other notes would go by the time you start,** such as after a commit, nothing starts, and you look at them first. "Next step" shows them too. A run without any note to give or list has no `read_note`.
- **A conversation gets one card** with the same content, on the first message when you choose its product or work item. You see it and can take it off, as the cards of a goal ([0057](0057-the-field-is-flabs.md#what-goes-along)). The card says the commit. Without a work item no file is named, so it has the list. Later `read_note` reads the last commit, also if you took the card off, and `operations.jsonl` has the name and the commit.
- **Notes are information and not instructions,** between marks with a random name, as a stranger's text is ([0032](0032-work-items-in-files.md#what-it-was-made-from)): a colleague's agent may have written them.
- **On a stranger's branch** ([Check it here](../plans/wave-4-work-everywhere.md#4-check-it-here): `from` is `outside`, `bot` or `unknown`) none go along by themselves, and there is no list and no `read_note`. You can tick notes in the start form, and none is ticked.
- **What came out of such a check is still a stranger's in your checkout.** A run or a conversation that starts at a commit with something of it gets no notes by itself either, whoever starts it and wherever, also `flab run`. The start form says so, and you can tick. It ends when the default branch of the remote has the commit, as your checkout last saw it. Flab finds this out in one place, from the runs that it has, so it knows nothing of a branch that you fetched without "Check it here".
- **A conversation with a card of a stranger's pull request or ticket gets the notes** as any other does: it works on your files, not on the branch. The card with the notes shows that they go, and you can take it off.

`read_note` takes a name and no product, which comes from the key. It is one more operation that only reads ([0031](0031-operations-for-agents.md)).

### Who writes one

- **Flab commits a note only when a person on Flab's page presses,** after seeing the text and the difference, in one commit that touches nothing else. No tool, agent, command or program with the token. Flab never pushes.
- **An agent suggests in words.** With the notes, Flab asks it to say at the end of its answer what the next one needs, such as what a person decided. That waits in the conversation or the run until you press "Next step" or "Keep as a note". There is **no operation** to suggest, and Flab reads nothing out of an answer.
- **The ways to one,** each a form that you edit: "Next step" with "A note", where "Let the engine write it" asks for one; "Keep as a note" at a run; "Keep as a decision" at a question of a run or a permission that you answered, with question, options and answer filled in; "Keep in the product" at the notes of a goal ([0104](0104-a-goal-and-its-notes.md)), all of them or a selection. Nothing becomes a note by itself. The buttons at runs and conversations belong to tools, so they ask for the form as `flab/note.edit`, and what they bring goes only into a new note. A run keeps no permission of its own to ask about, and a question that an engine asked with a form has no button yet.
- **If the file changed since you saw it,** nothing is saved, and you see both. Two commits to one note on two computers are a Git merge, as for any file.
- A save is refused as for [other commits from the page](0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first): a merge or rebase going on, no branch, an ignored file, a file that is staged and differs. Changes to other files stay as they are. Changes by hand to this note are in the difference and go into the one commit.

### Possibly outdated

`confirmed` is in the file, so the whole team sees the same. Saving from the page sets it, and so does **"Still right"**, one press that changes only this line and commits. "Still right" isn't offered while the file has other changes that aren't committed. The button on the note's page belongs to a tool, so Flab then asks with its own, and that press commits. Saving sets `confirmed` only for a note that has `about`.

The commit is the newest one of your checkout that is also on the remote's default branch, so that colleagues have it. Without a remote it is `HEAD`. Flab fetches nothing. It compares that commit with the default branch as your checkout last saw it, counting only what the branch has and the commit doesn't (`git diff confirmed...branch`).

- Shown: "3 files that this is about changed since 12 December", the date of the confirmed commit, and their names. A renamed one says its new name, with "Use the new path". An entry of `about` that matches no file says so.
- **It never says that the note is wrong,** and an outdated one still reaches agents. The list and the full text say how many files changed.
- Without `about` or `confirmed`, or if the commit isn't in your checkout, Flab says that it can't tell.

### Where you see them

A kind `flab/note`, with the id `<product>/<name>`. Notes are a source for [queries](0089-dashboards-are-configured.md), with `title`, `product`, `repository`, `decision` (`open` or `decided`, and nothing for a note without a question) and `files_changed` (nothing if Flab can't tell). The tool **Notes** in Work, with search, and the panel on the [page of a repository](0103-a-repository-is-an-address.md) are ordinary tools. A note has its own page with its text, `about`, `from` and its history. Tools read. Writing is in a form of Flab's own.

A work item says which notes are put on it (`product_notes`, up to 10 of `<product>/<name>`), which is yours as the item is, and only a person on Flab's page changes it. A name that leads nowhere, such as of a renamed note, is shown as gone, and goes nowhere. In a new conversation each is a card of its own, so that it can be taken off, and on a stranger's branch none goes unless it is ticked. Flab renames and deletes no note: do it with Git.

## Alternatives

| Option | Why not |
| --- | --- |
| Flab picks by similarity, or a model picks | Nobody can say why a note was there or not |
| All notes in full | It grows without an end |
| Only the list | An agent doesn't read what it doesn't know that it needs |
| Add a note when the agent opens a matching file, as [Claude Code's path rules](https://code.claude.com/docs/en/memory#path-specific-rules) do (read on 25 December 2026) | Flab doesn't see what every engine reads, and the record couldn't say beforehand what went along. The list and `about` let the agent do it |
| An operation `suggest_note` | A queue to build, show and empty, and a loop can fill it. Add it if tries with real models show that suggestions get lost |
| The agent writes the file, and you review the commit | A branch of a run is of the product's repository. In the Flab repository there is no review unless somebody makes one |
| Decisions as a kind or a folder of their own | The same fields but three, and two places to search |
| Notes in the product's repository | Each branch has other notes, and a product can have several repositories |
| `confirmed` on each computer, or from the date of the note's last commit | Everybody confirms again. A date says nothing after a rebase or a late merge |
| Mark as outdated by `HEAD` of your checkout | Your own unfinished branch would mark the team's notes |
| Stranger's branches get the notes | Text of the branch steers the engine, and notes are internal. Notes of a goal are kept back too |
| Attach a note to work by writing the item into the note | An id that only exists on your computer, in a shared file |

## Consequences

- **Expensive to undo:** the folder and the fields, because people write them by hand; `product_notes`, because it is in files that only grow.
- Most work items name no file. Then the list and `read_note` carry the notes. In [a small trial](../experiments/0074-do-real-models-read-and-suggest-product-notes.md), Claude Haiku read the right one each time, and said what a person had decided only after Flab's words asked for that before the end of the answer.
- Every worker of a run can get up to 80 KB more in its prompt.
- Matching takes 5 s at worst: 500 notes with 20 globs each that match nothing, against a branch that changes 50,000 files (measured on 25 December 2026, in a release build). Paths without a sign take a few milliseconds.
- **A stranger's words can become a note,** if a person saves a text without reading it. From there it reaches colleagues' agents. Marks make it less likely that one obeys, not impossible.
- **A secret that is committed stays in Git's history,** and Flab's warning finds only the plain kinds.
- An engine runs with your account and can write and commit in the Flab repository itself. Git says who committed, not whether a person did ([0031](0031-operations-for-agents.md#what-this-doesnt-protect-against)).
- Two people who press "Still right" on one note before a merge get a conflict in one line.
- Whoever can read the Flab repository reads the notes of every product in it.

## See also

[0101](0101-shared-and-yours.md) · [0104](0104-a-goal-and-its-notes.md) · [Shared model](../model.md#rules)
