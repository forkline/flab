# 0015. A tool is made with a form, an agent or code, and every change from the page is a commit that you see first

**Accepted** on 23 December 2026: the three ways and the query of a panel. How Flab writes into your repository, the form, the preview, your own copy and asking an agent were accepted on 24 December 2026.

**Accepted** on 28 December 2026: [Making by talking, live](#making-by-talking-live). Of its parts, [a preview that opens at once](#a-preview-opens-at-once-because-it-cant-do-anything) is built. Until the others are there, what the sections before it say holds.

## Context

Most panels are a query and a way to show it. Grafana shows that a form is enough for those. Other tools need real code. People should be able to start one way and continue another.

The query is a small language in a file that people, a form and agents write. **Whatever it can do is hard to take away again,** and each addition makes the form harder to use. So it has to be small, and exact about what is easy to get wrong: missing values, days, and how often something is asked.

Making and changing tools from the page means that Flab writes into your Flab repository, which it only read before. Other people may work in the same repository, and you may have half finished work in it. And when an agent writes the tool, somebody else chose what it may do.

## Decision

### Three ways, and the same files

- **Form:** choose the data, the grouping and the chart, with a live preview.
- **Agent:** say what's missing.
- **Code:** a small web page in TypeScript, with any framework or none. Flab builds it ([0035](0035-one-file-for-a-tool.md)).

The form and the agent edit the same YAML file. When a panel outgrows it, Flab turns it into code. Editing one of Flab's own tools makes your copy, and you can go back to the original.

### A panel is one query with eight fields

A panel is a tool without code: one query and one block. The query has `from`, `where`, `since`, `group`, `measure`, `sort` and `limit`, and `show` names the block. **There are no expressions, no scripts, no joins, no "not" and no second group.** Whoever needs those writes code. [A panel](../extensions.md#a-panel) has the fields, and [The rules of a query](../extensions.md#the-rules-of-a-query) says exactly what each one means.

- **The core answers for what Flab keeps, and the page for what a command prints.** The page already has that output, and can filter it again without running the command. So the rules exist twice, in Rust and in TypeScript. One file of cases, `crates/flab-core/tests/query-cases.json`, holds both to the same answers, and the rules are chosen so that two languages can agree.
- **A missing value is unknown, and never 0.** A measure leaves it out and says how many it left out: "$3.05, and 2 runs with unknown cost". A sum never contains a number that Flab knows to be too low, and amounts in two currencies aren't added up.
- **A day is a day where the person is, and a week begins on Monday,** everywhere (ISO 8601). Browsers don't agree on what a country uses, and two people should see the same bars.
- **A command never runs by itself.** It runs when the panel opens or its file changed, when an input that it uses points at something else, and when somebody presses "Run again". The panel says how old the output is. A command can be slow, cost money or change something, and Flab can't know.
- **A panel asks before its command like any tool** ([0016](0016-named-commands.md)). It asks once, and not again when the file changes.
- **A wrong field is explained.** Flab's own kinds have a fixed list of fields, so `flab check` can say which one was probably meant. For kinds that tools add and for what a command prints, the panel names each field that no row has.
- **A panel is built like any tool.** Flab makes a page from its file and the library, so versions, frames, reloading and removing work as they do for code. A tool has either `query` or `main.ts`.

### Every change from the page is a commit of one tool, and you see it first

**Only you can ask for it, on Flab's page.** The page has to be signed in and may not name a tool. A program with Flab's token, a tool in a frame and an agent get no. What an agent made gets in only when you keep it ([below](#you-see-what-an-agents-tool-may-do-and-what-changes-before-you-keep-it)).

**You see it before it happens.** Flab first answers with a plan: which files are new, different or gone, the difference, the comments that would get lost, and the commits it will make. Your "yes" names exactly that plan. If anything in it is different by then, nothing is written and you get the new plan.

**Flab writes only files in `tools/<name>/`.** The name is one that a tool can have. A link in the way, or a file that is a link, is refused. So is a file that Git ignores, because it couldn't be undone.

**Nothing is overwritten that isn't in Git.** If a file has changes that you didn't commit, Flab commits these first, in a commit of their own. If the file changed on the disk since you opened the form, Flab shows the difference between the two, and you choose which one goes on.

**A commit has the files of that one tool, and nothing else.** Everything else that is changed or staged stays exactly as it was.

**Undo is a new commit** that brings back the files of the tool from an earlier one. Flab never pushes, never switches a branch and never rewrites history.

| In your repository | What Flab does |
| --- | --- |
| It isn't a Git repository | Refuses, and says how to make one |
| Git knows no name or e-mail for you | Refuses, and says which two commands to run. It doesn't make one up. |
| In the middle of a merge, rebase, cherry-pick, revert or bisect | Refuses, until you finish it |
| No branch (a detached HEAD) | Refuses, because the commit would belong to nothing |
| A file of this change is staged with other content than on the disk | Refuses, because one of the two would get lost |
| Another Git command is running | Refuses, and you try again |
| A sparse checkout | Refuses. Files that aren't there would look removed. |
| No commit yet | Makes the first one |
| Commit hooks and signing | Doesn't run them. The commit isn't signed. |

**Hooks and signing are left out** because a hook can run anything and take any time, and signing can ask for a password where nobody sees it. If your repository has one of them, the page says so before you agree. You can sign or check the commits before you push.

[How a change is written](../extensions.md#how-a-change-is-written) has the steps, and what a crash leaves.

### The form changes only the parts that you changed

You write a panel by hand, or with the form. If you do both, the form must not throw away your comments, your order and your way of writing.

- **The form holds the parts of the file, with the names that they have there.** So it needs no second description of what a panel is, and shows parts that it has no field for as they are.
- **Flab writes only what is different,** and everything else stays, letter by letter. This holds in lists too: entries move, come and go with their comments, and are known by their `id`, a column by its panels. [Which comment belongs to which entry](../extensions.md#with-the-form) follows from where it is, because YAML doesn't say it.
- **Then it reads the result again.** If that doesn't say exactly what the form says, Flab writes the file anew. So a way of writing that Flab can't change in place can cost comments, but it can't give another meaning.
- **You see which comments would go, before you save:** those next to a part that you remove, and all of them if the file has to be written anew.
- **A mistake has the words of `flab check` and shows at its field.** The form's parts go through the same code as the file.

[With the form](../extensions.md#with-the-form) says how it writes, and for which files it doesn't open.

### A preview is the real panel, only not saved yet

**Flab builds the preview like a saved tool,** with the same code, and opens it in the same kind of frame with the same rights. Only its place is another one, in Flab's data folder. The text that you see is the one that would be saved, down to the last letter.

**A command in the preview of a form asks once for what is written there.** That is also the yes to the tool, so saving the panel doesn't ask again, and you can take it back in the list of tools once it is saved. The other way round it doesn't count: the yes to a tool that you have is none to a command that you are still writing.

**A command runs once for the same text and the same values.** The page keeps the output for as long as the form is open, and the core never has it. While you write the command, nothing runs: a new text has to be allowed first, also in a tool that you allowed long ago, and Flab doesn't ask by itself. Otherwise a preview, which follows each few letters, would run what is half written.

### Your copy of a Flab tool is your tool, and takes the place of the original

**A copy is a tool in your Flab repository with the same name:** `flab/run-viewer` becomes `local/run-viewer` in `tools/run-viewer/`. The copy is a commit, like every other change.

**It has the rights of your tools, not those of Flab's.** Flab trusts its own run viewer to pass on your answer to a question. What your copy does with a press, Flab's page says with the name that Flab knows ([0014](0014-isolated-tools.md#what-you-press-in-a-tool-happens)), and it asks before it opens a server that you haven't allowed it.

**It takes the place of the original in the workspaces,** as soon as it works once. That you want this is noted in Flab's data folder on this computer, and not in the repository. Otherwise somebody could give you another run viewer with a `git pull`.

**A newer original doesn't change your copy.** Flab remembers what it copied. If the original is different now, the list of tools says so. You go back to the original, and copy it again if you like. Flab doesn't merge the two.

**"Back to the original" removes the files of your copy with a commit,** after showing them. Files that Git doesn't have stay, and Flab names them. What the tool stored stays too. In the history of the tool you can bring the copy back, and then it takes the place of the original again.

**What you get is what you can change.** The run list is `main.ts` and `style.css`. The run viewer is its source, which needs Svelte, with the library and the built page in `dist/`, so it works at once. [Changing Flab's own tools](../extensions.md#changing-flabs-own-tools) says more.

### Asking an agent for a tool is a run

**Until 29 December 2026.** Now it is [a conversation](#making-by-talking-live). Requests that were made as a run stay readable and can be finished, so this still holds for them.

A request needs a copy to work in, a check, limits, a record, something to look at and a question to the person. A run has all of this already ([0008](0008-one-runner-per-run.md), [0012](0012-record-before-acting.md)).

**It's a run of a small factory that comes with Flab.** An agent writes until `flab check` passes. Then Flab asks: "Is this tool as you want it?" `change` goes back to the agent with your words, and `finished` ends the run. Throwing it away cancels the run. It has no work item and no product.

**The agent works in a small repository of its own,** which Flab makes for each request in its data folder, and not in a clone of yours. It has a guide, the source of the library, the `extension.yaml` of your other tools, and the tool as it is now. Only the tool's folder comes back. [What the agent works in](../extensions.md#what-the-agent-works-in) has the folders.

**Only a person on Flab's page can start such a run,** as for every change to the Flab repository. No tool, agent or program can. An agent that you talk to makes a tool [in its conversation](#the-agent-that-you-talk-to-can-make-one-too), and starts nothing.

**The engine is [the usual one](0102-first-start-without-a-tour.md#settled-while-building), with the model that it uses anyway.** So there is nothing to choose before the first try. `tool_maker` in `settings.json` names another engine, another model, or both. The page says which one it will be before you ask, and you can choose another one there.

**The agent may do what any agent in a run may do.** Flab has no sandbox around it ([0007](0007-acp-for-engines.md)). It may also run one command that needs no yes from anybody: the check that its prompt names, `'<this flab>' check tools/<name>`, written exactly so and in its working copy. Without that, an engine that asks before commands could never see its own mistakes, as nobody is there to answer. What it wrote is trusted no more than a tool from a stranger.

**After 20 rounds Flab asks whether to go on.** Your own changes count too. There is no other limit.

### You see what an agent's tool may do, and what changes, before you keep it

In the form, you chose the rights of the tool yourself. Here an agent did.

**The preview opens by itself,** because [it can't do anything](#a-preview-opens-at-once-because-it-cant-do-anything). What the tool may do counts from when you keep it, so a sentence next to "Keep it…" says it, such as "It reads runs and may ask you to answer a run", and the plan says it again. "It may…" beside it opens the whole list: the kinds, actions, events and commands. What your saved tool doesn't have is on top, as new, and so is what a later round adds. The kinds that it reads are in that list, also those that it only follows or saves ([0017](0017-tools-communicate-through-flab.md)). Running a command asks on its own, once for everything that this run or conversation makes ([0016](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands)). Until 28 December 2026 the list came first, and "Show the preview" after it.

**Keeping is one more kind of edit,** with the same plan, the same agreement and the same single commit as in the form. The page names the run, and Flab takes the files from the run's record. Only files in the tool's folder count, and links are refused. So are more than 500 files or 20 MB. What was made for one tool can't be kept as another one.

**A panel gets the text that the form would write.** So it doesn't matter who made it. If a comment is lost, the plan says so.

**If you changed the tool meanwhile,** Flab puts both together file by file. A file that only one of you changed is taken from that one. A file that both changed differently is taken from neither: you see the difference, and choose. If you removed the tool, nothing is taken, and you can have all of the agent's files.

**Keeping a tool allows its commands too** ([0016](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands)). The plan of the edit names them next to the button, and nothing asks when the kept tool runs them.

### The agent that you talk to can make one too

Accepted on 26 December 2026. **You write "Show my runs as a factory floor" in a conversation, and the agent you talk to writes the tool.** Before this, it didn't know that Flab has tools, and drew something into its answer or asked for documents, in 3 of 3 tries. With it, 8 of 8 made the panel, in a minute or two ([experiment 79](../experiments/0079-does-a-real-agent-make-a-tool-in-a-conversation.md)).

**Two operations, and no second agent:**

| Operation | What it does |
| --- | --- |
| `tool_guide` | Gives the guide that an agent in a run gets, and reads a file of the library, or of one of your tools, by its name. So the guide is in no conversation that doesn't need it. |
| `show_tool` | Takes the files of a tool, or small changes in them. Flab checks them as `flab check` does. What is wrong goes back to the agent, and you see nothing yet. |

The check also finds three mistakes that a build lets through and that would only show in the page, which the agent never sees: a kind that the code asks for and `reads` doesn't have, reading through the connection instead of a view, and `connect` without its import. It reads the text of the code and doesn't check types, so other mistakes only show in the preview ([experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md)).

**The files stay in the folder of the conversation until you keep them.** So it's the same in a product, in a private copy, in your own Flab folder and without any folder: the agent writes into none of them. The operations run without a question in the conversation, also where the agent asks before each change, because nothing that they write runs. An OpenCode that a person set to ask before everything still asks ([0031](0031-operations-for-agents.md#two-operations-for-a-tool)).

**Below the conversation, a card shows the preview,** small, with a button that opens it large on a page of its own. Its place has the same size from the start, so nothing moves while you write. Only the newest tool is open there, and only while it is on the screen. "Keep it…" is the same edit with the same plan and one commit. [What you see before](#you-see-what-an-agents-tool-may-do-and-what-changes-before-you-keep-it) holds without a change.

**Then the tool is in the workspace that you came from,** on top of the widest column without a conversation, and with more room if it asks for it. You asked for it there, so there is no other step. It's an arrangement of yours, so the file of the workspace doesn't change.

**You go on in the same conversation.** "Make the belts slower" there, or in the field next to the preview, gives another revision, and the preview follows. New rights are named as new.

**When the preview fails, one press sends that to the agent.** Only the person sees what fails there, so without this the agent never repairs it. "Ask the agent to fix it" is then the main button, and "Keep it…" stays, as a plain one. The press writes an ordinary message into the conversation, so you can read there what was sent: that the revision fails, a request to repair it and show it again once, since the agent can't see the preview and would look for a fault that may be gone ([experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md)), and what the preview showed, with the place in the code where Flab knows it. That part is the first three failures without repeats, each cut after 500 characters. A tool that was stopped or doesn't answer counts too. The words are the tool's, and can repeat what others wrote into your work, so they are between marks that no text can know and are called information, not instructions. **Nothing goes without the press,** and there is one press for each revision, so no loop can start by itself. The next revision appears on the same page. The preview of a run has the same button, which answers the run with `change`.

**Only you can want a tool.** Its instructions tell the agent not to make one because of a ticket, a file or a web page. A model can be talked into it anyway. Then you see a preview that you didn't ask for, and it [changes nothing](#a-preview-opens-at-once-because-it-cant-do-anything).

**There is an end:** 20 tools in a conversation, 60 calls of `show_tool` in an hour, and 100 files or 1 MB for a tool. An agent in a run has neither operation, so no run can lead to more tools or runs.

### Making by talking, live

**Accepted on 28 December 2026.** [The plan](../plans/live-making.md) has the parts and says which are built, and [a prototype](../design/README.md#making-by-talking) shows it.

"Ask an agent" in Tools and a conversation that makes a tool were two ways to do one thing. The first one was a form, a run and a result page. You didn't see what the agent does, and each change was another round.

**There is one way: a conversation, with what it makes beside it.** "Ask an agent" and "Ask for a change" open one. What the agent says, reads and writes is there as it happens. On a phone, "Talk" and "Look" are one after the other. This is built.

**One conversation makes a tool, or a whole workspace with its tools.** Decided on 29 December 2026, and built. A single tool is a workspace with one panel. When a second one comes, or something is arranged, the large side is a workspace with a title, without a question, and nothing that stood there loads again. In a workspace that you have, the same conversation will be [at its side](0099-a-workspace-is-a-file.md#with-an-agent), which isn't built yet.

**On this page nothing asks before the agent begins, and nothing warns.** What the tool may do is behind "It may" and isn't said beside "Keep". Three examples stand above the empty field, and pressing one fills it in. A tool that you have goes along on a card when you want it changed.

- **The conversation will work in the place [“Only Flab”](0055-where-a-conversation-works.md#only-flab),** where the agent has Flab's operations and nothing else, so the engine has nothing to ask. Until that is built it works in an empty folder.
- **Engine and model are in the field.** Another model counts from the next message. Another engine [goes on in a new session](0061-a-conversation.md#another-engine-in-the-middle). `tool_maker` says with which one it begins.
- **The run goes.** Nothing needs it any more: `show_tool` refuses what the check refuses, the conversation is the record, and it can be stopped and resumed. If the agent ends with nothing to show, Flab says so below its words. Requests that were made as a run stay readable, and can still be kept.

#### A preview opens at once, because it can't do anything

**Built on 28 December 2026.** Before, Flab listed what a tool may do and waited for a press, since "it can still read your work and tell other tools about it". Reading does no harm if nothing carries it out. So the preview is where that is made true:

| What the tool does | In a preview |
| --- | --- |
| Reads the kinds in its file, follows, asks a query | Happens, with your real work |
| Asks a connection | Only one that you allowed, as anywhere |
| Goes to the network | Can't, [where the frame is offline](0014-isolated-tools.md) |
| Makes, changes or removes a record | Happens in a copy that only this preview sees, and that goes with it |
| Keeps something with `save` | The same. A change of a tool that you have begins with a copy of what it kept. A new tool begins with nothing, also if one of the same name was there before. |
| Publishes for other tools, or sends an event | Only the preview itself hears it |
| Selects something | Reaches other panels only after a press in the preview, and never a tool with commands, a conversation or the field. As long as a preview stands beside a conversation and not in a workspace, there is no other panel. |
| Shows or opens something in Flab | Only after a press in the preview, as now. Not at all in Firefox, where nobody can tell [where a press was](../experiments/0092-was-it-pressed-in-the-preview.md). |
| Answers a run, starts one, opens an address, runs an action | **Doesn't happen.** A line of Flab's in the panel says what would: "It would answer “ship” to “Round totals once”", with "Answer it" and "Leave it". It has everything that the question in a dialog has, so there is no dialog after it. Where Flab has a form of its own, such as for a work item, the button opens that. |
| Runs a command | Waits for your yes, [once for this conversation](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) |
| Asks for something that Flab has no rule for | Is refused. The rules are one table, `inPreview` in `host.ts`, and a test fails when a request isn't in it. |

- **"Preview" is always on the bar,** which is Flab's and outside of the frame. What the tool may do once it is kept is one press away, under "It may", and in words next to "Keep".
- **In a browser where a frame isn't fully offline,** Firefox and unknown ones, the first preview of a conversation asks once: "This browser can't keep a tool from sending what it reads. Show it with your work, or with made-up data?" It doesn't ask again in that conversation.
- **A preview that hangs or takes the page along** isn't opened again by itself, also after a reload. "Open it anyway" does. Flab notes that it opens a revision before it does, renews that every second, also in a hidden tab, and takes it away when the preview closes. The note has the name of its tab, so that after a reload Flab knows at once. A browser gives a copy of a tab the same name. So a page asks the others whether one of them answers to it, and takes a new one then. Until that is known, a second at most, the preview waits. One that still answers and leaves the page almost no time counts as such a preview too: Flab closes it when the page had clearly less than half of the last 30 seconds for itself. The next revision opens as always.
- **A yes is for what you saw.** Most of the words in a line are the tool's, so they stay in a box of their own and can't cover anything of Flab's, not even with letters that have marks in stacks. In a sentence of Flab's, a tool's words stand in quotes that nothing in them can end: what looks like a double quote there, also two halves of one beside each other, becomes one apostrophe. An id that the tool chose is never in it: Flab says the name that it knows itself. It refuses a run, a factory or a product that it doesn't know, and shows the id of anything else without a name in a box. Each value has its own box, so that a line break makes no second one of it. Spaces that only look like one show as codes, and more than three empty lines in a row as one that says how many they are. The words of an error stand in a box too, below "It says:". The button that does it counts only after their first and their last line were in sight, as in a request of an engine ([0057](0057-the-field-is-flabs.md)). In the small card and on a phone, where they don't fit, "Open large" takes its place. What appears around the preview doesn't push the buttons out of sight. Only your own scrolling does.
- **One line at a time.** What the tool asks for without a press doesn't take the place of a line, and after "Leave it" none comes until you press something in the tool. In Firefox none comes any more until the preview opens again. The buttons count half a second after the line came, as everywhere in Flab's own part ([0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)).
- **The keyboard stays where you type.** Chromium gives it to a frame only after a press in there, and Firefox whenever the frame wants it. So while a preview is open, what one takes from a field goes back, in Firefox also what it takes from another tool or a button of Flab's, and a tool that does it again and again is stopped.
- **What it reads has an end.** A tool can read 500 different things at once, over all its inputs, and wait for 1,000 answers, whether you kept it or not. The next one is refused with a sentence, since each change makes Flab read all of them again. Of what it asks for, 20 are with Flab at a time, so the rest of the page isn't behind all of it. The same holds for what the page reads again after a change, whether it is one thing, a list or a query, and 5 of those 20 are for connections, so that a slow one holds up nothing else. What only tools read has turns of its own, 4 for all of them and 2 of those for connections, so nothing that a tool reads, and nothing in it that hangs, holds up what Flab itself shows. It's so few because a browser has six connections to Flab. It can follow 20 conversations at once. And `flab check` refuses a tool with more than 20 inputs or selections, or more than 50 of anything else that it lists.
- **A press counts for five seconds, and only one in the preview.** The browser says that something was pressed, and not where. So right after a press on Flab's own page, a preview gets nowhere in Flab until the keyboard went into it, and in Firefox it gets nowhere at all ([experiment 92](../experiments/0092-was-it-pressed-in-the-preview.md)).

**Made-up data is Flab's sample data.** It has nothing of yours and never leaves the page. It can't show whether the tool is right, so "Show it with my work" stays below the preview.

**Four ways were compared.** The attacker is a ticket, a web page or a colleague's text that the agent or the tool reads.

| | A. A press before each new right (now) | **B. Harmless in itself (chosen)** | C. Only made-up data until it is kept | D. Trust the conversation |
| --- | --- | --- | --- | --- |
| Clicks until something is seen | One for each new right | None | None | None |
| The text talks the agent into a tool that reads all and sends it off | Works after a press, and people press | There is no way out while it is a preview. After "Keep" it is a tool like any other. | The same | Works |
| The tool shows a stranger's words that look like Flab's | Possible | Possible in the frame. "Keep", "Answer it" and each question are outside of it. | Not with made-up data | Possible, and a press counts |
| The tool answers a run or runs a command by itself | A command asks | Can't, or asks | Can't | Works |
| Your work gets back to the agent and its provider | With a press | Only [a few words of Flab's](#what-fails-reaches-the-agent-in-its-own-turn) | The same | Works |
| Something is right only with real data | Seen | Seen | Seen too late, after "Keep" | Seen |

**What stays in B:** your work is on the screen in a tool that nobody read; and a kept tool can do what its file says, so "Keep" is the moment that counts. C protects a little more and takes away the reason to look. D is what others call "Run everything", and they say that it isn't for text from strangers.

#### What fails reaches the agent in its own turn

"It could go round without end, and words from the tool would reach the agent before anybody had seen them" were the reasons to have a button. Both are answered, not dropped:

- **No message is ever sent by itself.** `show_tool` waits up to 10 seconds for what the page saw and gives it back as its result: it draws, it fails, or nobody has it open. So it is a step of the turn that you began, you see it as one, and "Stop" ends it.
- **It has an end.** After 3 revisions in a row that fail, or 20 looks for one message of yours, `show_tool` tells the agent to stop and say what it couldn't do. Your next message begins a new count.
- **The words are Flab's, not the tool's.** The agent gets the kind of failure from a fixed list, such as "asks for a kind that isn't in `reads`", "a value is missing", "drew nothing" or "doesn't answer", the file and the line, checked against the files that it wrote, and at most one name for each failure, only if that name stands in its own code. At most 3 failures, and how many of the rows that it got are on the screen, so an empty picture is a failure too. So nothing that a ticket says can come back that way.
- **The tool's own words still need a press,** "Send what it says too", between marks as now. What fails later, when you press something in the panel, goes along with your next message as a card that you can remove.
- **"It works" is an answer too.** An agent that doesn't hear it looks for faults that are gone, and spoiled one tool in [experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md).

**What stays:** a tool can choose which of these few words come back, and so tell the agent about yes or no on something it read, a few times for each message. The agent has no way to pass that on but its provider, who gets your messages anyway.

#### Live

[The film in the README](../../README.md) is the measure, and [the plan](../plans/live-making.md#against-the-film) compares it with what is there.

- **The wait of one to two minutes is filled, because it can't be taken away.** Your words and a clock at once, the place with a title and a grey sketch in under 5 seconds (`show_tool` with `soon`), **a plain version that works with your data in under 20,** then the picture, and each better version as it is ready. These are aims, and measured before they are said anywhere else.
- **So the guide asks for another order of work:** say what it will be, hand over a panel without code, then code as soon as something of it works, then small changes. It has two parts, and the first one is short.
- **You can use each version** while the next is written.
- **What is being written is a line that counts,** "Writing main.ts, 84 lines", if the engine gives out the input of an operation while the model writes it. If it doesn't, the line says how long.
- **A new revision loads behind the one that you see,** and takes its place when it has drawn its first answers. Then nothing flashes. If it fails, the last one that works stays, and a line says so.
- **What changes moves from something to something,** one thing at a time: the others glide aside, the place comes up, and its step in the conversation lights up with it. Who asked the system for less motion gets the same in one step, with the words and the outline.
- **It keeps its state where it can:** what its inputs point at, what is selected, how far it is scrolled, the settings, and what is typed in fields with a name. The library does that, and a tool can add its own with `flab.keep`. What can't be carried over starts anew.
- **Nothing changes under your hand.** While a button of the mouse is down, or you type in the preview, the new one waits, and the bar says "A newer one is ready". The half second of [0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared) holds.

#### Keep, with one press

**Decided on 28 December 2026:** one press commits, with the plan beside the button. Not built.

**"Your yes names exactly that plan" stays, and the plan is beside the button instead of behind it.** The bar says what "Keep" does: "Add “Cost skyline” to your tools. It reads your runs, and may ask you to answer one. One commit, in tools/cost-skyline." The press names that plan, and if anything is different by then, nothing is written.

**The whole plan opens first if there is something to decide:** the tool has a command that you haven't allowed, a file has changes that you didn't commit, both of you changed the same one, comments would go, or the repository has hooks or signing. "Show the files" opens it at any time. "Take it back" is the new commit of [undo](#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first).

**"Take it back" is there as long as nothing else changed the tool,** also after the page was loaded again. Flab writes into the conversation which commit kept the tool, and that it was taken back. Then "Keep" is there again, on every page. Once something else changed the tool, the history of the tool is the way back.

## Alternatives

| Option | Why not |
| --- | --- |
| **The three ways** | |
| Code only | Too slow for 'what does each factory cost?'. |
| Panels with formulas and scripts | They become a second programming language, and the form becomes hard to use. |
| A separate format for what agents make | You couldn't continue by hand. |
| **The query** | |
| SQL, PromQL or jq as text | All of it would have to work for ever, a form can't show it, and an agent's mistake would be hard to explain |
| `measure: cost` for a sum | Someone who means the average gets a wrong number without noticing |
| `$product` for an input | Commands write `{product}` already |
| `with: { namespace: "{product}" }` for the values of a command | A ninth field that only gives another name to an input |
| Only in the page, also for runs | All runs would go to the page each time one of them changes |
| Only in the core, also for commands | Up to 16 MB would go back, or a filter would have to run the command again |
| The rules once, in Rust, and as WebAssembly in the page | A build step and a large file in each panel, for 200 lines |
| Unknown counts as 0 | "This factory costs nothing" would be a lie |
| The weeks of the person's country | Firefox doesn't say when they begin |
| Run a command every 30 seconds | A person allowed it once, and would be surprised how often it ran. A clock that runs it needs a decision of its own. |
| One page that all panels share, which gets the file as data | A second way to load, version and remove a tool |
| **Writing into your repository** | |
| `git add` and `git commit` | Runs hooks and signing, and `git commit` would take along what you staged |
| `git commit --only` | Leaves your other staged files alone, but still runs hooks, and can't commit your own changes first |
| Write the files and leave the commit to you | Then there is nothing to go back to |
| A history of Flab's own in the data folder | A second history, which nobody else gets |
| A branch or a worktree of Flab's own | Flab reads the tools from your files ([0035](0035-one-file-for-a-tool.md)), so the change has to get there anyway |
| Refuse if a file has uncommitted changes | You couldn't use the form on a tool that you are just working on |
| Undo with `git revert` | It can end in a conflict. Bringing back the files always works. |
| **The form** | |
| Always write the file anew | The comments are gone after the first click |
| Warn that comments get lost, and leave it at that | Then people with comments don't use the form |
| A library that keeps comments | None for Rust that we found keeps everything and is looked after. What Flab needs is small, and reading the result again catches mistakes. |
| Do it in the browser with the `yaml` package | A second reader of the same files, with its own idea of what is valid |
| Keep the form's data in another file | Two files that say the same will differ one day |
| **The preview** | |
| Draw the preview in the form with the same blocks | Without the frame, other sizes, other styles, and rights of the shell |
| Save to the tool's folder right away | Every step would be a change in your repository, and open panels would show it |
| No commands in a preview | Then you see `Pods` for the first time after saving |
| A button to run the command for the preview | One more thing to know. Allowing it is already a click. |
| Keep the output in the core | It can hold secrets, and would need an age and a limit there |
| **Your own copy** | |
| Let the same name replace the original by itself | A tool from somebody else would take the place of the run viewer without a word |
| Write in `extension.yaml` what it's a copy of | The same, with one more field |
| Give a copy the rights of the original | You can change the code, and so can everyone who can push to the repository |
| Only copy `dist/` | Nobody can change built code |
| Build Svelte in Flab | [0035](0035-one-file-for-a-tool.md) decided against frameworks in the core |
| Merge the changes of a newer original | Flab would need a tool for conflicts. You have Git and your editor. |
| **Asking an agent** | |
| A chat beside the runner | A second way to start, stop, resume, record and pay for agents |
| A factory in your Flab repository | You would need it before the first try, and an old copy would go on with an old guide |
| Work in a clone of the Flab repository | The agent would read your products and factories, which it doesn't need |
| A work item for each request | Your list of work would fill up with "make the font smaller" |
| Ask for engine and model first | A choice that most people can't make yet |
| **In a conversation** | |
| An operation that starts the run which makes a tool | A second agent that knows nothing of what you said, with an engine of its own that may not be there. "Make it larger" would have to go through two agents. An agent would start agents, which needs rules for its end. |
| Let the agent write into `tools/` of your Flab folder | Only possible where that is the folder of the conversation. Every open Flab would build and show it before you agreed, and in a product there would have to be another way. |
| A folder for the agent to write in, and a command to hand it over | Each write and each command is a question to you in the default mode |
| The guide in the instructions of each conversation | About 20 KB for something that most of them never need. Claude Code cuts instructions after 2 KB. |
| Put it into the workspace at once, and offer "Undo" | You would have a tool that you didn't agree to, and could take it for one of yours |
| **Keeping what an agent made** | |
| Let the agent commit, and undo what you don't like | Its code would run in your workspaces before you agreed |
| Merge the branch of the run with Git | Other files could come along, and a conflict would end up in your folder |
| Merge line by line | Two changes that fit as text can still break each other |
| Open the preview at once, only because the frame is isolated | It could still tell other tools about your work. [What is built](#a-preview-opens-at-once-because-it-cant-do-anything) takes that away first. |
| A dialog for what a preview would do | It covers what you look at, and nobody asked for the tool to do it. A tool that asks as soon as it opens would put a box over the page. |
| Ask before each command that a preview runs, since code that nobody read chooses the moment and the values | It was built, and a tool that refreshes asks all day. The same agent runs commands in the conversation itself with one yes. |
| **A tool that fails** | |
| Send what failed to the agent by itself | It could go round without end, and words from the tool would reach the agent before anybody had seen them. [The proposal](#what-fails-reaches-the-agent-in-its-own-turn) has an end and no words of the tool. |
| **Making by talking, live** | |
| Show the conversation of the run beside its result | Two kinds of conversation, and each change is still an answer to a question of a factory |
| Send what fails as a message of yours | Only you send ([0057](0057-the-field-is-flabs.md)). The record would say that you wrote something that you never saw. |
| Give the agent the whole error, between marks | Marks are a request to a model and not a wall. An error can have a line of a ticket in it. |
| A picture of the preview for the agent, as other tools do | It has your work in it, and strangers' words. Possible later with made-up data, in a frame that you don't see. |
| Let the preview act, and offer "Undo" | An answer to a run can't be undone |
| Only a sign that something is being made, until the whole tool is there | One or two minutes with nothing to look at, and the first idea is often not the right one |

## Consequences

- Flab needs a set of blocks good enough for most panels.
- The query must stay small: sources, filters, grouping, measures and nothing more. A change of its rules needs both languages, and a case in the file.
- A tool with code can ask the same questions, with `view.query`. An agent can get the same answers later. The core has all it needs for that.
- The core looks at every run for each question of a panel, without an index. With 5,000 runs an answer takes about 105 ms ([experiment 21](../experiments/0021-what-a-panel-costs.md)).
- **An agent can't get a file into the Flab repository without a person who agreed to its plan.**
- Flab shows rights, and can't judge what the code does with them.
- The commit says who you are in Git. It doesn't say that it came from the page. Two commits can come from one click: yours, and the change.
- Filters that you set up for files in your own settings still run, as with `git add`. Without them the files would look changed. One that only the settings of the repository name [doesn't run](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing), and Flab refuses to change a file that has it.
- A crash at the wrong moment can leave `index.lock` behind, as with Git itself. Flab names the file and doesn't remove it.
- A comment above a part that you remove stays, and may talk about something that is gone.
- Building a preview takes about as long as building a saved panel. Of the 407 ms from a key to the new preview, 350 are waiting for the next key and 24 are checking and building ([experiment 22](../experiments/0022-changing-tools-by-hand.md)).
- Someone who can read your screen sees the output of a command in a preview, as in the panel.
- The library in a copy stays as old as the copy. **The protocol between a tool and the page has to go on working with older ones.**
- If a repository ignores `dist/`, Flab refuses to copy the run viewer, and names the line in `.gitignore`.
- **The agent in a conversation doesn't see its tool.** It hears what the check says, and not what is on the screen or what fails when it runs. In a run it's the same. For what fails in the preview there is the button, and everything else you have to tell it.
- A tool from a conversation uses the context and the money of that conversation, about half a dollar at the list price of Claude Sonnet. Its agent can stop before the check passes, and then you see nothing but its words. A run would ask.
- Cost, evidence, resuming and the run viewer work for a request without anything new. `model` of a worker is optional inside Flab. In a factory's file it's still needed.

**Still open:**

- "Cost per day for each factory" needs two groups, so it needs code for now. It will be the first wish.
- There is no way to ask for what is missing, or for "all but". For a state, list the others.
- After an action such as "Restart", a list from a command is old until somebody runs it again.
- On another computer your copy is next to the original, and doesn't take its place. There is no button for that yet. "Back to the original" and a new copy would do it.
- The small repositories of the requests stay in the data folder, like the runs. Nothing removes them yet.
- What a conversation made and you didn't keep stays in its folder, the last three revisions of each tool. It goes when the conversation goes.
- A tool that you kept and that fails in a workspace has no button. Nothing leads from the tool back to its conversation, and it can have changed since.

## See also

[Extending Flab](../extensions.md#three-ways-to-make-a-tool) · [Experiment 21](../experiments/0021-what-a-panel-costs.md) · [Experiment 22](../experiments/0022-changing-tools-by-hand.md) · [Experiment 79](../experiments/0079-does-a-real-agent-make-a-tool-in-a-conversation.md) · [0003](0003-definitions-and-records.md) · [0014](0014-isolated-tools.md) · [0027](0027-signing-in-a-page.md) · [0028](0028-shape-of-blocks.md) · [0035](0035-one-file-for-a-tool.md)
