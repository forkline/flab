# 0016. A tool reaches your computer only through named commands, and you allow a tool once

**Accepted** on 23 December 2026. Commands that follow came on 24 December 2026. **Changed on 29 December 2026:** you allow [a tool once with all its commands](#you-allow-a-tool-once-with-all-its-commands). Before, each command was allowed with its exact content.

## Context

A web page can't run `kubectl` or read a file, and many useful tools need to. There is no sandbox for a command: one that you allow can do whatever you can. So the rules here say what can run, and make sure that a value never becomes a command.

- **A tool fills in values,** such as a namespace, and a value can come from anywhere: a cluster, a commit message, an agent. With a shell, a value such as `x; rm -rf ~` would be a second command. Without one, a value such as `--all` can still turn into an option.
- **Flab reads tools as they are saved** ([0035](0035-one-file-for-a-tool.md)), so a `git pull` can bring a new command into an open page.
- **A script changes all the time while a tool is made.** At first Flab allowed each command with the exact content of its files, and asked again after every change. Whoever makes a tool with an agent met that question several times in an hour, read the first ones and pressed the others. It also stopped nothing: the agent can run the same script itself, and a product's tests change with a `git pull` too.
- **Commands hang, print without end, or outlive the tool that wanted them.** Some, such as `kubectl logs --follow`, never end by themselves and are only useful while they print. Flab may stop only its own child, through the handle that it got ([0008](0008-one-runner-per-run.md)).

## Decision

How a command is written, with every field and number, is in [Extending Flab](../extensions.md#a-tool-that-runs-commands).

### A tool names its commands

- A tool lists the commands it needs in its `extension.yaml`, each with a name. A command can be a script in the tool's folder.
- You allow a tool once, with all its commands.
- A closed tool does nothing. Work that has to continue in the background is a factory automation or a connector.

### A command is a list of words

**Flab starts the program itself, without a shell.** The text is cut at its spaces, and each part is one word. The first one is the program.

- **A value never becomes more than a part of one word,** whatever is in it: spaces, quotes, `;`, `$()` and line breaks are plain characters.
- **The program can't be a value.**
- **What needs a shell is a script in the tool's folder.** `sh -c` and its relatives are a mistake, because a value could end up in their text. Characters that only mean something to a shell are a mistake too where the command is written as text. Otherwise you would wait for a pipe that is never there.
- **A value that begins with a dash is refused where it could be an option.** That is at the beginning of a word: `kubectl delete pod {name}` with `--all` would delete every pod. It is allowed in `--title={title}`, because the word begins with the command's own text, and after `--`, because programs don't read options any more there.
- **The tool gives every value, and no others.** One that is missing or that the command doesn't have is refused.

### You allow a tool once, with all its commands

| Tool | Your yes | It lasts |
| --- | --- | --- |
| **You kept it from its preview** | "Keep it" is the yes, because its plan begins with the commands, and the button counts only once the last one has been in sight. There is no second question. | Until you take it back or remove the tool |
| **You kept it with a [workspace](0099-a-workspace-is-a-file.md#with-an-agent)** | One, with its first command. That "Keep" is for several tools and doesn't name their commands. | The same |
| **An agent makes it in a conversation** | One, with the first command that a tool of this conversation runs, for all commands of all tools that it makes | As long as the conversation, or until you take it back |
| **It came into your Flab repository in another way:** you wrote it, or it came with a `git pull` | One, with its first command | As for a tool that you kept |
| **It is an extension of somebody else** | The one when you added it ([0072](0072-what-an-extension-is-made-of.md#trust)) | As for a tool that you kept |

- **A command or a script that changes doesn't ask again,** and neither does a new command of the same tool. Whoever changes it is you, your agent, or somebody whose changes you pull, as with everything else in the repository.
- **A form is different while you write in it.** The page makes its preview again with every few letters, so there a command runs only if it is what the tool has already, or what you allowed last in the form ([0015](0015-three-ways-to-make-a-tool.md)).
- **A yes belongs to a folder.** A tool of the same name in another repository asks for itself.
- **A preview goes by the conversation that made it.** An agent can show a new version of any tool without a question, also of one that you kept long ago. So your yes to that tool says nothing about the preview, and the yes of one conversation nothing about another. Asking for a tool on the page works like a conversation of its own.
- **Only a page that is signed in can allow something.** A program with Flab's token can't, and neither can an agent or a page in the name of a tool. Whoever has the token can run what you allowed. The mark that says which conversation made a preview is written by Flab, and no agent can choose it.
- **The answer names what was on the screen.** That is the command and the others that the yes is for, and beside "Keep it" all commands of the tool. If one of them is different by then, Flab shows them again, also when the tool already has all that you wanted to keep.
- **What you allowed is in Flab's data folder and never in Git,** with when and by whom. The Tools workspace shows it, and takes it back. A yes to one command from before 29 December 2026 still counts for that command.

The [commands that prepare a private copy](0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy) are no command of a tool. They are allowed on the same page by the same person, and their yes is kept beside these, but it is to their text, so each change asks again.

**What runs is one version:**

- **The command of the version that you see counts.** Flab keeps a command and its files with the page. While the newest files have a mistake, the last version that worked goes on with its own commands and its own scripts. A tool whose folder is gone runs nothing.
- **Flab reads the files once and starts a copy of them.** So a script that is half saved doesn't run.
- **A file that Flab can't stand behind is a mistake,** such as a link that leads out of the tool's folder, and `flab check` says so.

**What you risk, in plain words:** a script that changed runs without another question, also after a `git pull`, or when an agent changed it that may write in your Flab repository. It can do whatever you can. Look at the changes there as you look at those of your products.

### The question belongs to Flab

- **A tool can't put a dialog in front of you.** A line in its panel says that it wants to run something, and the question opens when you press the button there. So a tool can also ask right after it opens.
- **It is short, and the rest is behind a press:** the command, the names of the others that the yes is for, and that they can do whatever you can. Its files in full, the folder, the values that the tool chooses and what it gets from your environment are there for who wants them. Characters that draw nothing appear as their code, such as `⟨200B⟩`, and so do spaces that only look like one. Each value has a box of its own, and more than three empty lines in a row are one that says how many.
- **"Allow" counts only once the end of the command and of the others has been in sight,** as in [the question of an agent](0055-where-a-conversation-works.md#what-you-see-before-you-answer). On a small screen a line says that you have to scroll. What is folded says that it is, and doesn't count.
- **The line in the panel is there in full,** also if it leaves the tool little room. The tool waits anyway.
- **"Allow" counts after half a second,** as every button that appears by itself does ([0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)). The question of an action comes right after a press in the tool, and the next press there would be on its way already. "Don't allow" and `Esc` count at once, and the way back has the focus.
- **Without your answer, the tool waits.**
- **After a "no", the tool gets no for that command until it's opened or loaded again,** or one of its commands changes. So it can't ask until you give in.

### A command runs in a new folder and ends when nobody waits

- **A new folder for each start.** It is in Flab's data folder, has a copy of the files that the command names and nothing else, and is removed afterwards. So a script that uses a file which nobody named doesn't find it, and that is noticed at once. The folder and the copies cost about 3 ms ([experiment 20](../experiments/0020-ending-a-command-with-its-request.md)).
- **A command gets a short list of variables,** and not everything that Flab has: the usual ones such as `HOME` and `PATH`, and those that it names in `environment`, whose names the question shows with the details. Flab often starts in a terminal that has keys for other services, and a command shouldn't get them without anyone noticing. This is no protection against a command that means harm, because it can read your files, Flab's token included.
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
| **What a yes covers** | |
| Exactly one command with the content of its files, until 29 December 2026 | A question for each change, which people answer without reading, and which stops nothing that the agent couldn't do by itself |
| No question at all for a tool of the repository | Nobody would have said yes to a tool that came with a `git pull`. Opening it would run it, while the tests of a product run only when somebody starts them. |
| A yes that ends when words of others come into the conversation, or after an hour, as decided on 28 December 2026 | It asked again in the middle of the work, and nobody could say why. The agent reads the same words and can run commands itself. |
| Let your yes to a kept tool count for its next preview | An agent in any conversation could use it for a script of its own |
| Read the scripts from the working files when the command starts | The page could be one version and its script another, half saved one |
| Find what a script itself uses | Not possible for every language. A script finds nothing that isn't named, so it's noticed at once. |
| A dialog right after a click in the tool | The first command usually runs when a tool opens, without a click |
| **Running and ending** | |
| Run in the tool's folder | A script would use neighbours from another version, and `make` or `npm` read files that no word names |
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

**What a yes doesn't cover**

- It is for every value at once. A command such as `curl {address}` allows every address.
- A value can still mean something special to the program itself, such as `@file` for `curl`. Flab can't know that. The details of the question say which values the tool chooses.
- Flab only recognises shells. A value inside the text of `python -c` or `ssh host` is the author's responsibility, and the question shows it. A script has to quote the values that it gets itself.
- An approval doesn't prove that a person read it. It shows that a signed-in page said yes ([0027](0027-signing-in-a-page.md)).
- Taking an approval back doesn't end a command that is running.

**What Flab can't end**

- **A process that a command started can go on after Flab ended the command.** Often it ends by itself, when it writes to an output that nobody reads any more. In experiment 20 it went on for 1.7 seconds. In a script, start the last program with `exec`, and it is the one that Flab ends.
- If Flab itself is killed, its command goes on until it ends by itself. One that follows ends when it prints the next time, because nobody reads that, and a silent one stays. This is not tested, because no test here kills Flab. When Flab ends normally, it ends the command first.
- A command can't tidy up when it's ended.

**What a command has to live with**

- Saving a script makes a new version of the tool, so its panel loads again. Moving your Flab repository asks once more for each tool.
- A command that keeps a file for the next time has to use a place outside its folder.
- There is no input and no terminal for questions. A program that asks for a password on the terminal asks in the one where Flab runs, if there is one. Behind [Flab's window](0108-the-desktop-app.md) there is none, so it can't ask.
- The result comes at the end, unless the command follows. After a reload, a log starts again with what the command prints first.
- A program that waits for the reader can get behind. `kubectl` then shows older lines for a while. What a program keeps to itself before it prints is not in Flab's hands.
- Tools that come with Flab can't name commands yet. None of them needs one.

## See also

[Extending Flab](../extensions.md#a-tool-that-runs-commands) · [Running a command from a tool](../../ui/README.md#running-a-command) · [0014](0014-isolated-tools.md), for what the shell asks · [Experiment 20](../experiments/0020-ending-a-command-with-its-request.md) · [The earlier design](../research/earlier-design.md#what-to-pick-up-and-when), which wanted an approval for exact content
