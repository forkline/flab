# 0019. Flab opens on Today, which only reads your daily file, and what needs you is one set of rules

**Accepted** on 23 December 2026. The daily file and the rules for what needs you were accepted on 24 December 2026. On 25 December 2026, "Finished" became "Since you looked", and questions from connections were added. Both were built as [part 3 of step 28](../plans/wave-4-work-everywhere.md#3-since-you-looked).

## Context

People usually start the day with "what needs me, and what do I do next?". Many already keep a daily note. Lists that only grow, and repeated warnings about old work, stop being read.

- **A daily file is private:** a diary, names, health. It's written by hand, so every line can be anything. And everyone has another place for it.
- **The board of tickets has a column "Needs you"** ([0070](0070-providers-and-connections.md)), and Today begins with a list of the same name. If they disagree, nobody trusts either.

## Decision

### Flab opens on Today

- It shows what needs you, the agenda, what you're on now, what to look at again, what waits, and what came out.
- It shows a few items, most urgent first. Old work appears as one count, once a week.
- At the end of the day Flab drafts what was done and what carries over, and you correct it.
- Today is an ordinary workspace made of ordinary panels, so anyone can change or replace it.

What each panel shows is in [the default view](../extensions.md#the-default-view), and how high a panel is in [0099](0099-a-workspace-is-a-file.md).

### The daily file

**V1 reads your daily Markdown file and never changes it.**

- **The setting is one line in `settings.json`,** which stays on this computer. Where your notes are is nobody's business.
- **The line says itself where it goes.** It begins with `/` or `~/`, only the year, the month and the day are filled in, and `..` doesn't work.
- **Flab reads two sections,** below a heading that says "Agenda" or "Tasks": lines that begin with a time, and lines of a list with a checkbox. Everything else is ignored.
- **Only today's file.** Nobody can ask for another day.
- **A kind of its own, `flab/day`.** A tool gets the lines that count only if `flab/day` is in its `reads`. It never hears the path, or what else is in the file. Flab itself shows the person below the tool which file it is and what is wrong with it.
- **Flab keeps nothing of it.** The core reads the file for each question, and doesn't write its text or its path to the data folder, a run or a log. It tells the browser not to store the answer.
- **A file that is too large, or isn't a file of text, isn't used,** and Flab says why. Of a long one it takes a fixed number of lines and counts the others.
- **A task becomes a work item when you agree.** That is the one way for words to leave the file. Flab shows them first, as always. The item says `flab/day` and the day in its `source` ([0032](0032-work-items-in-files.md)). Flab checks that the words are those of the task. So an agent reads them as yours, and not as information from strangers. The file stays as it is.

The exact rules and limits are in [the daily file](../extensions.md#the-daily-file).

### What needs you

**Two lists with the same rules.** Whatever is under "Needs you" on the board is on Today too. Today has more, because runs without a ticket, conversations and work items can need you as well. The rules themselves are in [What needs you](../extensions.md#what-needs-you).

- **The rules are functions of the library,** `needsYou` and `asksOf`, so your own tool can use them. A test compares them with the board for every combination of facts.
- **One thing differs:** when a ticket is closed while its run still asks you something, the board says "Done" and Today still has the run. The ticket is done, and the run waits.
- **The most urgent first, by a fixed order of reasons.** Each row says why it's there and leads to where you act. Somebody who asks comes before a review, a review before what stopped half way, then what is to look at again, then failed checks.
- **Who asks can be a run, an engine in a conversation, or an agent of a connection,** such as a foreman on Forkline. The last is the part that isn't built.
- **Nothing twice.** A ticket, the work item that was made from it and the runs of that item are one row, which names the others behind it.
- **Calm.** It shows five rows and a button for the others, and only the ones where somebody waits for your answer have a colour. A conversation that stopped half way counts for a week, and after that it's only old.
- **It never says "Nothing needs you" if it couldn't ask.** Each source is read on its own. If one fails, the others are still there, and a sentence names what is missing. Then it says "Flab knows of nothing that needs you."
- **Flab never guesses what you're on.** "Now" is the work item that you chose.
- **You read a question here, and answer it where it is.** An answer often needs the change next to it. A form in two places would also be two places to keep right.
- **The draft at the end of the day says only what Flab knows,** and is made without a model. Once you change it, Flab doesn't touch it any more, until you ask for a new one.

### Since you looked

[Extending Flab](../extensions.md#since-you-looked) says what is in it.

- **It never has what needs you.** A pull request of yours with failed checks is in "Needs you", and only there. Once it no longer needs you, it moves over, if it's new. Where one part of a thing needs you, the row there stands for all of it.
- **Whatever belongs together is one row:** a pull request, the agent that reported it, the run and the work item. Both lists join things in one place, so they can't group them differently. Only addresses and links that Flab has count, never a title.
- **Each row says who says so:** "Flab's checks passed", "Checks passed on GitHub", "Forkline says". A report isn't evidence ([0081](0081-every-way-of-working.md)).
- **A check of a branch says what was checked,** "Checks passed here, of robin's pull request", and is one row with that pull request, also without a work item ([0032](0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item)). "The run succeeded" alone would say less than was run, or more.
- **What left nothing is one line with a number.** Forty agents that found nothing to do aren't forty rows.
- **What couldn't be seen is said,** once, below the rows. With any of it, an empty list says what Flab knows of, and not that nothing happened.
- **Flab asks connections only while the list is on the screen,** when it opens and then every five minutes. Another workspace or a hidden page asks nothing.
- **"Since" is the last look on an earlier day,** as for "Finished". A conversation counts as opened while the page has it on the screen, and Flab keeps only that time, with what the page keeps for its tools.
- **The tool keeps its name,** `flab/finished`, so that a workspace of yours and the last look go on. Your own copy of it stays as it is.

## Alternatives

| Option | Why not |
| --- | --- |
| **Where Flab opens** | |
| Open on a conversation | It asks you to know what you want before showing what's waiting |
| Open on a dashboard of everything | A wall of warnings hides the two things that matter |
| **The daily file** | |
| Replace the daily file from the start | You'd have to trust Flab with a working routine before it has earned it |
| The setting in `studios/today.yaml` in the Flab repository | Others can read it, and each computer has another path |
| Lines with a time anywhere in the file | "10:32 talked with Ana" in a diary would become an appointment |
| Give tools the whole file | They would get what nobody meant to share |
| Refuse links | Many people have their notes in a folder that is one. Flab reads the file, and says where it really is. |
| Tell the core to watch the file | One more thing that can fail, for five seconds |
| Write a mark next to a task that became a work item | V1 never changes the file |
| **What needs you** | |
| Exactly the same list on the board and on Today | The board would have rows without a ticket, or Today would miss things |
| A list that the core makes | Your own tool couldn't change it, and Flab's own would have a shortcut |
| A score for each thing | Nobody could say why something is first |
| Everything that is due in red | After a week of it, nobody looks |
| Say once a day that something is old, for each item | That is what makes people close such a panel |
| Answer a question on Today | A second form to keep right, away from the change that the answer needs |

## Consequences

- Work items need a next step, something they wait for and a date to look again.
- Without a calendar connector, the agenda comes from the daily file. A calendar can give a `flab/day` later, or a kind of its own. That stays open.
- Any tool can show the agenda in another way, if you give it `flab/day`. Such a tool can store what it reads, as with every kind. The page for a new tool shows that it wants it.
- The same task on another day is another thing, because some come back every day.
- What you chose, the last look and the draft are in the small storage of each tool, so all your browsers share them.
- A page for a conversation comes with [step 13](../plans/wave-4-the-working-day.md#step-13-conversation). Until then, its row leads to Flab's plain view of any thing.

## See also

[Extending Flab, the default view](../extensions.md#the-default-view) · [What needs you](../extensions.md#what-needs-you) · [The daily file](../extensions.md#the-daily-file) · [Step 16](../plans/wave-4-the-working-day.md#step-16-today) · [0099](0099-a-workspace-is-a-file.md)
