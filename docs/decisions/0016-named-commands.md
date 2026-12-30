# 0016. A tool reaches your computer only through named commands, and you allow each one with its content

**Accepted** on 23 December 2026. Commands that follow came on 24 December 2026. **Accepted** on 28 December 2026, and not built: [Once for a conversation](#once-for-a-conversation).

## Context

A web page can't run `kubectl` or read a file, and many useful tools need to. There is no sandbox for a command: one that you allow can do whatever you can. So the rules here say what exactly you allow, and make sure that nothing else runs.

- **A tool fills in values,** such as a namespace, and a value can come from anywhere: a cluster, a commit message, an agent. With a shell, a value such as `x; rm -rf ~` would be a second command. Without one, a value such as `--all` can still turn into an option.
- **Flab reads tools as they are saved** ([0035](0035-one-file-for-a-tool.md)), so a `git pull` can bring a new command into an open page.
- **A script can use other files next to it,** and those could change without a question.
- **Commands hang, print without end, or outlive the tool that wanted them.** Some, such as `kubectl logs --follow`, never end by themselves and are only useful while they print. Flab may stop only its own child, through the handle that it got ([0008](0008-one-runner-per-run.md)).

## Decision

How a command is written, with every field and number, is in [Extending Flab](../extensions.md#a-tool-that-runs-commands).

### A tool names its commands

- A tool lists the commands it needs in its `extension.yaml`, each with a name. A command can be a script in the tool's folder.
- You allow a command once. Flab asks again only if it changes. Changing the page doesn't ask.
- A closed tool does nothing. Work that has to continue in the background is a factory automation or a connector.

### A command is a list of words

**Flab starts the program itself, without a shell.** The text is cut at its spaces, and each part is one word. The first one is the program.

- **A value never becomes more than a part of one word,** whatever is in it: spaces, quotes, `;`, `$()` and line breaks are plain characters.
- **The program can't be a value.**
- **What needs a shell is a script in the tool's folder.** `sh -c` and its relatives are a mistake, because a value could end up in their text. Characters that only mean something to a shell are a mistake too where the command is written as text. Otherwise you would wait for a pipe that is never there.
- **A value that begins with a dash is refused where it could be an option.** That is at the beginning of a word: `kubectl delete pod {name}` with `--all` would delete every pod. It is allowed in `--title={title}`, because the word begins with the command's own text, and after `--`, because programs don't read options any more there.
- **The tool gives every value, and no others.** One that is missing or that the command doesn't have is refused.

### You allow a command with its content

**What you allow is exact.** An approval belongs to:

| Part | Why |
| --- | --- |
| The tool's folder and the command's name | Another tool with the same command asks for itself |
| Everything in the command's entry, its limits included | It is what you saw |
| The content of every file of the tool that the command uses | A script is where the work is done |

- **A file counts** if a word of the command names it or it is in `files`. The page of the tool, comments, the way the YAML is written and the values don't count.
- **Programs outside the tool's folder don't count either.** Flab doesn't notice an update of `kubectl`.
- **A file that Flab can't stand behind is a mistake,** such as a link that leads out of the tool's folder, and `flab check` says so.
- **The command of the version that you see counts.** Flab keeps a command and its files with the page, as one version. While the newest files have a mistake, the last version that worked goes on with its own commands and its own scripts. A tool whose folder is gone runs nothing.
- **What runs is what you allowed,** because Flab reads the files once, compares that content and starts a copy of it. An answer in the page names the content that was on the screen. If it's different by then, Flab asks again.
- **Only a page that is signed in can allow something.** A program with Flab's token can't, and neither can an agent or a page in the name of a tool. Whoever has the token can run what you allowed.
- **An extension of somebody else gets one yes for all its commands,** for exactly the files that you saw ([0072](0072-what-an-extension-is-made-of.md#trust)). None of them can be allowed or taken back alone.
- **Approvals are in Flab's data folder and never in Git,** with what was allowed, when and by whom. Each command has one. A newer one replaces it, so going back to an older script asks again. The Tools workspace shows which commands are allowed, and takes that back.

### The question belongs to Flab

- **A tool can't put a dialog in front of you.** A line in its panel says that it wants to run something, and the question opens when you press the button there. So a tool can also ask right after it opens.
- **"Allow" counts after half a second,** as every button that appears by itself does ([0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)). The question of an action comes right after a press in the tool, and the next press there would be on its way already. "Don't allow" and `Esc` count at once.
- **It shows all of it:** the command, its files in full, the folder of the tool, where it runs, which values the tool chooses, and what it gets from your environment. For a changed command, it shows the difference first. Characters that draw nothing appear as their code, such as `⟨200B⟩`, and so do spaces that only look like one. Each value has a box of its own, and more than three empty lines in a row are one that says how many.
- **It says plainly that the command can do whatever you can.**
- **The way back has the focus.** Without your answer, the tool waits.
- **After a "no", the tool gets no for that command until it's opened or loaded again,** or the command changes. So it can't ask until you give in.

### In a preview

**A tool that you didn't keep yet asks with a line in its panel:** "It would run “pods” on your computer", with the command and the values. "Run it" goes on to the question above if the command isn't allowed. **It asks for one that is allowed too, and each time that the tool runs it,** because a preview [opens by itself](0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything), and you said yes to the command in a tool that you know. The yes is for the command and the values in the line, once: a tool could show harmless values first and run the command with others after it. A list that refreshes itself asks again and again there. [One yes for a conversation](#once-for-a-conversation) is what makes that easier.

### Once for a conversation

**Accepted on 28 December 2026, not built.** While an agent [makes a tool with you](0015-three-ways-to-make-a-tool.md#making-by-talking-live), its script changes with each revision, and each asks again. So the question has one more answer there: **"Run it, and later ones here without asking".**

| It counts for | It doesn't count for |
| --- | --- |
| Commands of tools that this conversation made, in their preview | Tools that you kept, or that another conversation made |
| While the preview is on your screen | Work in the background |
| Until you take it back, Flab ends, or the conversation rests for an hour | The next conversation |
| As long as only your own words went into it | **It ends when something by others comes in:** a card, a part of a tool that you pointed at, the words of a failure, or a tool or workspace of the repository that the agent read |

- **It is never offered first.** The first command of a conversation is read and allowed as always.
- **Each one that runs is a line in the conversation,** with the whole command. The bar says "Commands run without asking", with "Stop that".
- **"Keep" shows every command in full and asks for it.** What ran in the preview isn't allowed for the tool.
- **Only in the place ["Only Flab"](0055-where-a-conversation-works.md#only-flab).** Elsewhere the agent has read files and pages, and nobody knows whose words it follows.

**What you risk, in plain words:** a command can do whatever you can, and you haven't read this one. The rule only makes sure that nobody but you and the model had a part in it. A model can be wrong by itself. So it is an offer, and the answer that Flab suggests stays "Run it".

### A command runs in a new folder and ends when nobody waits

- **A new folder for each start.** It is in Flab's data folder, has a copy of the files that you allowed and nothing else, and is removed afterwards. So a script that uses a file which you didn't see doesn't find it, instead of running it. The folder and the copies cost about 3 ms ([experiment 20](../experiments/0020-ending-a-command-with-its-request.md)).
- **A command gets a short list of variables,** and not everything that Flab has: the usual ones such as `HOME` and `PATH`, and those that it names in `environment`, whose names the question shows. Flab often starts in a terminal that has keys for other services, and a command shouldn't get them without anyone noticing. This is no protection against a command that means harm, because it can read your files, Flab's token included.
- **A command knows that a tool started it.** With `FLAB_IN_TOOL`, which is always set, `flab` doesn't do what only a person may do, such as writing in a conversation, or signing a browser in with `flab open` or with `flab` alone ([0027](0027-signing-in-a-page.md#one-command)).
- **A command has limits for its time and for what it prints.** It can raise them, up to a ceiling. Runs have no limits unless you set some. A tool's command does, because a panel waits for it, and nobody looks at what it does in the background. Work that takes longer belongs into a factory.
- **The request is the leash.** The page asks with one HTTP request, which stays open until the command ends. Flab ends the command when a limit is reached, when Flab ends, and when the request is gone: the tool was closed or loaded again, it gave up, you pressed "Stop", or the page was closed. There is no list of running commands, no id and no second request that could get lost. In experiment 20 the command had ended 60 ms later at most.
- **Flab ends exactly one process:** the one it started, through its handle, and at once. It never looks for others.
- **A page runs three commands at the same time,** and the others wait. A browser opens only six connections to one address, and Flab needs some for itself.
- **The answer says how it ended.** `unknown` means that Flab stopped answering, so nobody knows how far the command came.

### A command that follows

- **`follows: true` says that a command doesn't end by itself.** Then it has no limits, and naming one is a mistake. You allow it like any other command, and the question says that it doesn't end by itself.
- **The tool gets the text in pieces,** as the command prints it. A panel and an action can't use such a command.
- **Nothing piles up and nothing gets lost.** Flab reads the next piece only when the tool has taken the last one. A program that prints faster than that has to wait, as in a terminal.
- **It ends when nobody looks any more:** another selection, "Stop", closing the tool or the page. The open request is the leash here too, and Flab ends only its own direct child.
- **A page follows two commands at once.** A third is refused with a reason, for the same six connections.

## Alternatives

| Option | Why not |
| --- | --- |
| **How a tool reaches the computer** | |
| A backend program for each tool | It runs with your full user account, so approving it means trusting everything it does. |
| A general shell | The approval would mean nothing. |
| Ask every time | People stop reading and approve everything. |
| **Words and values** | |
| A shell line, with values quoted by Flab | One mistake in the quoting, and a value runs. Scripts inside scripts need it twice. |
| Quotes in the text, as a shell reads them | It would look like a shell line, and people would expect the rest of a shell too |
| Pass a leading dash on, and warn in the docs | Nobody thinks of `--all` while writing `delete pod {name}` |
| Put `--` in front of values by itself | Not every program knows it |
| Describe each value: its type, what it may be | A second language in the file. A script can check its own arguments. |
| **What an approval covers** | |
| Allow a tool as a whole | It changes with the next save |
| Only the command's text | `bash report.sh` stays the same while the script does something else |
| Every file in the tool's folder | Each change of the page would ask, and then people stop reading |
| Read the scripts from the working files when the command starts | The page could be one version and its script another, half saved one. A change between the check and the start would have to be caught. |
| Find what a script itself uses | Not possible for every language. A script finds nothing that isn't named, so it's noticed at once. |
| A dialog right after a click in the tool | The first command usually runs when a tool opens, without a click |
| A yes for a conversation in general, also with cards and files (see [the proposal](#once-for-a-conversation)) | A ticket would choose the command |
| Keep all approvals ever given | Bringing back a script with a known hole wouldn't ask |
| Ask for a change of a limit only if it grows | One more rule to explain, for a rare change |
| **Running and ending** | |
| Run in the tool's folder | A script would use neighbours that you never allowed, and `make` or `npm` read files that no word names |
| Run in the product's folder | A tool doesn't know where that is. A script can go there. |
| Pass on every variable, or all but those that look secret | Nobody can guess which ones are |
| Pass on nothing | `kubectl` and `git` need `HOME` and `PATH` |
| Start, get an id, and ask for the result | It needs a list, a sign of life from the page and a way to stop by id. A lost request would leave a command running. |
| End a command and everything it started | That needs a signal to a group or a search, and Flab stops only its own child ([0008](0008-one-runner-per-run.md)) |
| Ask it to end first, and wait | The handle can only end it at once. Another signal needs the process id. |
| **Following** | |
| Run the command again every few seconds | Lines twice or not at all, and a new process each time |
| Drop lines when there are too many | A log with silent gaps misleads |
| A limit for time, only a larger one | The log would stop in the middle of an incident |
| A WebSocket | A second kind of connection, with its own signing in and its own end |
| Go on in the background, and show it again later | Then something has to find and end what was forgotten |

## Consequences

**What an approval doesn't cover**

- You allow every value at once. A command such as `curl {address}` allows every address.
- A value can still mean something special to the program itself, such as `@file` for `curl`. Flab can't know that. The question says which values the tool chooses.
- Flab only recognises shells. A value inside the text of `python -c` or `ssh host` is the author's responsibility, and the person sees it in the question. A script has to quote the values that it gets itself.
- An approval doesn't prove that a person read it. It shows that a signed-in page said yes ([0027](0027-signing-in-a-page.md)).
- Taking an approval back doesn't end a command that is running.

**What Flab can't end**

- **A process that a command started can go on after Flab ended the command.** Often it ends by itself, when it writes to an output that nobody reads any more. In experiment 20 it went on for 1.7 seconds. In a script, start the last program with `exec`, and it is the one that Flab ends.
- If Flab itself is killed, its command goes on until it ends by itself. One that follows ends when it prints the next time, because nobody reads that, and a silent one stays. This is not tested, because no test here kills Flab. When Flab ends normally, it ends the command first.
- A command can't tidy up when it's ended.

**What a command has to live with**

- Saving a script makes a new version of the tool, so its panel loads again. Moving your Flab repository asks for every command again.
- A command that keeps a file for the next time has to use a place outside its folder.
- There is no input and no terminal for questions. A program that asks for a password on the terminal asks in the one where Flab runs, if there is one. Behind [Flab's window](0108-the-desktop-app.md) there is none, so it can't ask.
- The result comes at the end, unless the command follows. After a reload, a log starts again with what the command prints first.
- A program that waits for the reader can get behind. `kubectl` then shows older lines for a while. What a program keeps to itself before it prints is not in Flab's hands.
- Tools that come with Flab can't name commands yet. None of them needs one.

## See also

[Extending Flab](../extensions.md#a-tool-that-runs-commands) · [Running a command from a tool](../../ui/README.md#running-a-command) · [0014](0014-isolated-tools.md), for what the shell asks · [Experiment 20](../experiments/0020-ending-a-command-with-its-request.md) · [The earlier design](../research/earlier-design.md#what-to-pick-up-and-when), which says that an approval belongs to exact content
