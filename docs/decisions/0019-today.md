# 0019. Flab opens on Today, which only reads your daily file, and what needs you is one set of rules

**Accepted** on 23 December 2026. The daily file and the rules for what needs you were accepted on 24 December 2026. On 25 December 2026, "Finished" became "Since you looked", and questions from connections were added. Both were built as [part 3 of step 28](../plans/wave-4-work-everywhere.md#3-since-you-looked). [The queue](#the-queue-one-after-the-other) was proposed on 28 December 2026 and agreed on 30 December 2026. Built are what it needs from the core, [what a list says of each conversation and what you did with it](0061-a-conversation.md#what-a-list-says-of-each-one), and "Done", "Later" and "Pin" in [the list beside the conversation](0061-a-conversation.md#the-list-beside-the-conversation).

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

### The queue, one after the other

**That it comes, after [making by talking](../plans/live-making.md#decided), was decided on 28 December 2026. How it works was agreed on 30 December 2026. Going through it is built** since 2 January 2027, and so is [what it needs from the core](0061-a-conversation.md#what-a-list-says-of-each-one). Times for "Later" in the strip, an empty queue that opens the first one that comes back, and the way between the queue and Work [come next](../plans/live-making.md#11-later-pin-and-an-empty-queue). [The plan](../plans/live-making.md#the-queue) has the parts, and [a prototype](../design/README.md#making-by-talking) shows it.

There are two ways to work with agents. In one you stay: you plan, or change a workspace, and answer within seconds. In the other you ask, turn to the next thing, and come back when there is an answer. The second needs somebody who holds the place for you.

**These are two ways to look at the same conversations, and not two kinds.** Any one can be in either, with one press, and nothing about it is stored. So "there is no second kind of chat" and "no special mode" ([0081](0081-every-way-of-working.md)) stay true. A kind would have to be chosen before you know, and a plan that began as a quick question would be in the wrong one.

**Queue is a workspace of Flab,** after Today. In the middle is one thing that needs you, and at the edge are the others.

**In the middle is all that you need to decide, in this order:**

1. What you wanted: your last message, word for word, and how long ago
2. What came: the answer, the whole question of the engine, or why it stopped
3. What changed: files, checks, time and cost, and the change itself if it is short
4. The answers, or the field

"Show all of it" opens the whole conversation above. Nothing is summed up by a model: a summary that is wrong costs more than reading, and nobody could check it.

**The order is said in words, and there is no score:**

| | Why, as the screen says it | Within it |
| --- | --- | --- |
| 1 | "Pinned by you" | Your order |
| 2 | "It asks and can't go on" | Whoever waits longest |
| 3 | "It stopped half way" | Whoever waits longest |
| 4 | "It came back" | Whoever waits longest |

These are the reasons of [What needs you](#what-needs-you), in the same order, with "It came back" below. Within a reason, the queue has the longest wait first everywhere, because it is worked through and not only looked at. Below the field stands what is next and why: "Then: Rate limits. It asks and can't go on, for 2 min."

**After you send, answer or press "Done", the next one is there.** Only then.

- **Nothing moves by itself while something is in the middle.** What comes back gets its row at the edge and a word for screen readers. The rows don't change their order while the pointer or the keyboard is among them.
- **After an answer to a question** Flab stays for a second, because engines often ask twice in a row. A second question in that time is shown instead of the next conversation. It also stays if you press anything in that second.
- **What you type on goes nowhere.** For half a second after going on, no key and no press counts, and each key in that time begins the half second again.
- **"Skip" (`J`)** shows the next one, and this one comes again after the others. When you skipped all that are left, it says so, and doesn't begin anew by itself. **"Back" (`K`)** goes to the one before, with what you had typed.
- **"Later" (`L`)** has a time, or "only when something new happens". It comes back at the time or when something new happens, whichever is first, to the place that its reason gives it.
- **"Done" (`D`)** is for an answer that needs no reply. Having had it on the screen isn't enough, because you can look at one out of turn. One that was in the middle stays in the queue until you dealt with it, or left the tab.
- **"Pin" (`P`)** keeps one at the top, also while it works.
- **A press on any row** shows that one, also one that works. The place where you were is the next one again.
- **The keys count only while the keyboard is on the middle and not in a field,** so nobody who types a letter puts something off. Nor do they count while you read in the conversation itself, where a tool has the keyboard.

**An empty queue says what still works,** and for how long, and has the field for something new. If nothing is typed there, the first one that comes back opens by itself: nobody was reading anything.

**On a phone** the edge is a row of names above, which opens to the whole list. "Skip", "Later", "Done" and "Stay" are below the field.

**Which way opens by itself follows from where you are, and Flab guesses nothing from the words:**

| You begin or open it | It opens |
| --- | --- |
| In Queue | One after the other |
| In Work, at the side of a workspace, in Tools, "Plan with an agent" of a goal | Staying |
| From "Needs you" on Today, or a row "asks" in the navigation | In the queue, at that one |
| From the search, the map of agents, or a link | Staying |

**Changing it is one press:** "Stay in it" (`S`) in the queue opens it where it belongs, in Work or at its workspace, and "Back to the queue" (`Q`) goes back. "Send and go on" does both at once. A conversation on your screen in the other way isn't in the queue, and its next answer is, once you left it. Somebody who doesn't want a queue hides it, as any workspace, and then everything leads to Work as today.

**One list, and no third one.** What there is does this:

| Today | With the queue |
| --- | --- |
| **Needs you** (Today) | Stays, as the summary of everything, also of what isn't a conversation. Its rows about conversations and runs lead into the queue. |
| **Since you looked** (Today) | Stays: what came out. "Done" in the queue counts as looked. |
| **At work** | Goes from the list of tools. The edge of the queue says the same, from the same function, and takes a repository as `flab/at-work` does. A workspace that names it keeps it. |
| **Waiting, Now, Look again** | Stay. They are about work items and not about agents. |
| **Agents** | Stays: the map of one conversation and its agents |
| **The first page of the conversation tool,** with the last ones | Uses the order of the queue, and stays where one begins in Work |
| **All conversations** | Stays, for finding and deleting old ones |

**What isn't in it, at first:** reviews, tickets, work items and failed checks. One can't finish them there, and "4 more need you on Today" leads to them. Questions of a run are in it, with what the run viewer shows of the stage that asks.

**The edge is a tool, `flab/queue`,** and the order is the function `queue` of the library, so your own tool can have another one. Flab draws its own edge itself, as it does the list in Work, because no tool learns what you were done with or put off. A copy of the tool has the same order without that, and the buttons in the strip are only there beside Flab's own. Going on, "Later", "Done" and "Pin" are Flab's own buttons in the strip: no tool can put off a question or choose where your next press lands.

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
| **The queue** (proposed) | |
| Two kinds of conversation, quick and long | Somebody has to choose before knowing, and moving one would be a conversion |
| Remember for each conversation how it is looked at | One more state to see and to change, and where you are says it already |
| Go on as soon as something more urgent comes | It would take away what you are reading. The edge says it. |
| Several at once, side by side | Everybody can have that with a workspace. It shows more and decides nothing. |
| An order that learns, or that an agent makes | Nobody could say why something is first |
| The newest answer first | It is the one that you still know, and the others would never come |
| A summary of each conversation by a model | It can be wrong where it matters, and costs time in the moment in which you wait |
| All that needs you, also tickets and reviews | They can't be finished there, so they would only be skipped |

## Consequences

- Work items need a next step, something they wait for and a date to look again.
- Without a calendar connector, the agenda comes from the daily file. A calendar can give a `flab/day` later, or a kind of its own. That stays open.
- Any tool can show the agenda in another way, if you give it `flab/day`. Such a tool can store what it reads, as with every kind. The page for a new tool shows that it wants it.
- The same task on another day is another thing, because some come back every day.
- What you chose, the last look and the draft are in the small storage of each tool, so all your browsers share them.
- A page for a conversation comes with [step 13](../plans/wave-4-the-working-day.md#step-13-conversation). Until then, its row leads to Flab's plain view of any thing.

## See also

[Extending Flab, the default view](../extensions.md#the-default-view) · [What needs you](../extensions.md#what-needs-you) · [The daily file](../extensions.md#the-daily-file) · [Step 16](../plans/wave-4-the-working-day.md#step-16-today) · [0099](0099-a-workspace-is-a-file.md)
