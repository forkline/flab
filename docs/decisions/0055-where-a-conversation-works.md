# 0055. A conversation works in a private copy unless you choose your own folder, and a yes there counts for what the engine itself would remember

**Accepted** on 24 December 2026. **Accepted** on 28 December 2026, and not built: [Only Flab](#only-flab). **Changed** on 29 December 2026: [what "Allow here" is for](#what-allow-here-is-for). **Changed** on 31 December 2026: [how it reads](#what-you-see-before-you-answer). **Changed** on 2 January 2027: [what prepares a copy](#commands-that-prepare-a-private-copy), and [the branch that it starts from](#the-branch-that-a-copy-starts-from). **Changed** on 2 January 2027: [you can commit, push and open a pull request](#out-of-your-computer) by a press, and [that is also how a private copy is kept](#one-way-out-of-a-copy).

## Context

An engine in a conversation can change files and run commands, often without asking ([experiment 4](../experiments/0004-writes-outside-the-copy.md)). Runs already work in a private copy ([0008](0008-one-runner-per-run.md)). In a conversation, you also want to talk about what you are changing right now, and that isn't committed.

An engine can ask before it does something, and offers "once" and "always". In OpenCode, "Always allow" for one `echo` also allowed another one that wrote a file, in every later session ([research](../research/acp.md#permissions)). So Flab can't pass that on.

## Decision

### The places

You choose one when you start, and it stays the same, because an engine ties a session to its folder.

| Place | What it is | When |
| --- | --- | --- |
| **A private copy** | A copy of the repository as runs have it, at the commit that your checkout is on | The default for a product |
| **My folder** | Your checkout itself | Only if you choose it for this conversation. The next one starts with the default again. |
| **An empty folder** | A new folder inside the conversation's own | The default without a product |
| **Your Flab repository** | [That folder itself](#your-flab-repository) | Only without a product, and only if you choose it for this conversation |

The place is always on the screen, in a quiet line below the field, and "In your own folder" with its path. It has no colour of danger, because you chose it ([security](../security.md#walls-before-questions)). The copy is made with the first message, not when you open the form: opening something never does work.

### Only Flab

**Accepted on 28 December 2026, not built.** A fifth place, for a conversation that only [makes tools and workspaces](0015-three-ways-to-make-a-tool.md#making-by-talking-live): **the agent has Flab's operations and nothing else.** No files, no commands, no web, no other servers. It is what "Ask an agent" and "Change with an agent" begin with, and nobody has to choose it.

**So there is nothing to ask, and the three answers below stay as they are.** They are about what an engine does on your computer. Here it can't do anything there. It is a place with fewer abilities, not one with looser rules.

- **Claude Code:** started without its own tools (`--tools ""`) and with only Flab's server (`--strict-mcp-config`). Settings of yours that allow more don't count there, and hooks of yours are said as in [0100](0100-claude-code-through-an-adapter-of-flabs-own.md).
- **OpenCode:** a configuration for this session that denies everything but Flab's operations. `execute` is denied too, so it gets them as plain tools and not through a script.
- **An engine that can't do this** isn't offered there. A conversation in an empty folder can still make a tool, and asks as always.
- **Its folder is an empty one** of the conversation. What the agent writes goes through `show_tool`.
- **What it reads** is the guide, the library and your tools ([0031](0031-operations-for-agents.md#two-operations-for-a-tool)), and of a workspace [how it is made](0099-a-workspace-is-a-file.md#with-an-agent), never what the panels show. If you want it to know a ticket or a run, you put it on a card.
- **If it needs more,** such as your repository, it says so, and "Go on with your files" begins an ordinary conversation in a private copy, with a summary. The place of a conversation never changes.

**What this is worth:** a ticket on a card can still talk the agent into a bad tool. It can't make it read a file, run something or send something. **What it isn't:** a sandbox. It rests on the engine doing what its settings say, so each version of an engine is tested for it, and the runner ends the turn if a call comes that isn't Flab's.

### Your Flab repository

So that you can ask an agent to write a factory, a product's checks or an automation, a conversation without a product can work in your Flab repository itself. It is "my folder" for that one folder, and everything that holds there holds here: who may start it, what you see before and in it, that two can work there and say so, resuming, listing and removing, which takes nothing of the folder.

- **Flab names the folder, never a request.** It is the one in the settings. A request with a path is refused. It can only say which folder the person saw, and that one is [just compared](#what-you-chose-stays-chosen). Without a Flab repository, or if its folder is gone, nothing starts, and the form leads to "Setup".
- **It isn't a copy,** because a product is read as it is now, without a commit, and a tool or a factory draft is shown from the folder. What you would change in a copy, Flab wouldn't see.
- **The formats come from Flab.** The agent there has one more operation, `definition_guide`, with the format of a factory, of a product's checks and of an automation, good practice and examples that pass `flab check` ([0031](0031-operations-for-agents.md#the-formats-of-definitions)). No other conversation has it.
- **Flab's words are a start, not an order.** "Make a factory with an agent" on the Factories page and three commands put a prompt into the field, which you read and send ([0102](0102-first-start-without-a-tour.md#decision)). It asks once, makes one small thing, runs `flab check`, and commits, installs and pushes nothing.
- **Nothing else changes.** No operation writes settings or definitions. The agent changes files with its own tools, as in any folder, and "only a person on Flab's page" ([0102](0102-first-start-without-a-tour.md#settled-while-building)) stays for what Flab itself writes.

The record says that it is your Flab repository (`flab` in its place), so an older Flab reads it as "my folder".

### What gets into a copy

**Uncommitted changes.** Before the first message, Flab lists the files that you changed and didn't commit, with their sizes. "Take them along" copies the ones that you tick, as they are when the first message goes out. None is ticked at first. A link, a repository inside yours and a file whose name isn't UTF-8 can't be ticked, and the list says why.

- They become one commit on top of yours, only in the copy: "Your changes that weren't committed". So what the engine changes stays apart from what you had changed.
- Your checkout, its index and its `.git` aren't written to, and no content changes. Not even the dates of files in `.git` change when files are taken along. Making a branch sets some, and so does an engine that uses Git in the copy, as in runs. See [experiment 25](../experiments/0025-what-a-conversation-needs.md) and [the plan](../plans/wave-4-the-working-day.md#4-its-place).

**Ignored files,** such as `.env` and `node_modules`, stay behind. If the repository has a `.worktreeinclude`, Flab copies the ignored files that it names. Claude Code and Codex read the same file ([research](../research/conversations-in-other-tools.md)). Flab shows their names together with the uncommitted files, because they can be secrets. Links are never followed or copied. In the copy, Flab adds the names to Git's list of ignored files, so that they don't get into a branch. If a rule in the commit says that one of them isn't ignored, that one stays behind. Flab installs no packages by itself. [The product can name commands](#commands-that-prepare-a-private-copy) for it, and the engine can when you ask it to.

### The branch that a copy starts from

A copy starts at the commit that your checkout is on, as before. Where the repository has other branches, the line below the field also says "from `main`", and before the first message you can choose another one.

- The list has your branches, and then those that only a remote has, named as the remote's and said to be as they were last fetched. **Flab fetches nothing.**
- Files that you didn't commit go along only from the branch that your folder is on. They are changes of that one.
- The branch is turned into its commit when you choose it, and the conversation records the commit.

### Commands that prepare a private copy

A copy has no installed packages and nothing that is built. A product can name the commands for that, in `product.yaml`:

```yaml
prepare:
  commands: [pnpm install, just generate]
  timeout: 15m   # for each; 10 minutes if left out
```

They run with `sh` at the top of the copy, as you, in their order, before the agent's first turn, and in each new copy of a run. In a conversation their output is one step, which is folded. Each has its time limit, and Flab ends only the process that it started.

**Nothing runs without your yes.** It is asked and kept like the yes to a [named command](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands):

- **Only a page that is signed in can allow them.** A program with Flab's token can't, and neither can an agent or a page in the name of a tool.
- The yes is to the text of the commands, their order, the time limit and the repository's folder on your computer. **If one of these changes, Flab asks again**, and shows what you allowed before. So whoever can write into your Flab repository or pull into it gets no command run by that.
- It is kept in Flab's data folder, in `approvals/prepare/`, never in Git. You take it back where you choose the place of a new conversation.
- You are asked above the field of a new conversation. "Don't allow" starts this one without them. Without an answer, nothing starts, and neither does a run or an automation of that product.
- **Where the commit is on none of your branches,** such as a branch that only a remote has, Flab asks once more in the conversation before it runs them. The yes is to the commands, and what they run is what that commit says.

**If one fails,** the agent doesn't start. The conversation says which command and why, and shows its last lines. Your message waits, and "Try again" runs all of them again, as the product names them then, and asked first if they changed. "Go on anyway" starts the agent in the copy as it is. A run ends with an error that names the command and its last lines, and going on with it makes the copy anew.

What these commands write and Git doesn't ignore is part of the copy's changes, like anything else in it. A run prepares its copy from whatever commit it is started with, and doesn't ask once more where that commit comes from: starting it is a press of yours on that commit, and its checks run what is there too. The runs of checks on [a branch that somebody else may have written](0008-one-runner-per-run.md#a-branch-that-somebody-else-may-have-written) prepare nothing.

### What comes out of a copy

[Commits and a pull request](#out-of-your-computer), or a work item, a run or a note ([0057](0057-the-field-is-flabs.md#next-step-makes-work)), when you ask for it. Flab never merges. By itself it never pushes and never changes the checkout.

A run that starts from what is in the copy gets a branch `flab/<name>` of Flab's. It is one commit of the files as they are then, on top of your commit, without the commits of the copy. So what you took along and what the engine changed are together in that one commit, and Flab says so before. The engine's commits, and the one of your changes, stay in the copy: something that was committed there and removed again, such as a key, would otherwise get into your repository although nothing showed it.

### Out of your computer

**Accepted on 2 January 2027:** from a conversation you commit, push, open a pull request, see its checks and comments, and send what failed to the agent. **Each is a press of yours on Flab's page, and Flab never merges.** No tool, agent or run can press, nor a program with the token, nor anything that Flab does by itself, such as a wish that you saved.

**Before a press you see what goes where:** the branch, the branch that it goes into, the remote and its address without who signs in there, the files, the commits that a push would send, whether a pull request is there already, and the hooks that will run. If the branch, the remote, the files, a hook or its content changed since, nothing happens and you look again. Nothing is committed while the agent works.

| Step | What happens |
| --- | --- |
| **Commit** | The files that you chose, **as your `git commit` would:** your name, your hooks, your signing. The settings of the repository count here, unlike [everywhere else](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing). In a private copy, the commit gets a branch in your repository, on top of the commit that the copy began at, and your checkout stays as it is. The commits of the engine don't come along, as with a branch. Until your checkout has it, the dialog gives the command that brings it in, `git merge` and the branch, to copy. Flab never runs it. A press after which there is nothing to do or to copy closes the dialog. In "my folder", the checkout follows to a new branch, and other changes stay as they are. |
| **Push** | Your `git push` of that commit to a branch of that name. Never with force, never a tag, and **never to the default branch of the remote**. Which one that is, Flab asks the remote. If it names none, Flab doesn't push and says so. Only in an empty one it does, and says that this branch becomes the default. The push goes to the address that was shown. Flab doesn't push if the settings would send it elsewhere ([which ones](#what-the-settings-of-a-repository-can-do-to-a-push)). What the remote answers is shown. |
| **Pull request** | On GitHub, with your own `gh`. On another host the push works, and the address that the host names in its answer is shown. |
| **Checks and comments** | Read with `gh` when you press, and while the conversation is open for 30 minutes after that, less and less often. A failed check has its last lines. |
| **Send to the agent** | An ordinary message of yours. What you chose goes as cards, between marks that say that others wrote it and that it isn't an instruction. Its length is limited. |

- **Files that usually hold a secret,** such as `.env` or a private key, are listed without a tick, and it says why. You can tick them.
- **Nothing asks a question on the way.** A commit or a push that doesn't end within five minutes is stopped, and Flab says that a signing or a hook may wait for something. SSH asks your program for passwords if you have one, and never a terminal. A dialog of your desktop for a key can still come up. Flab stops only the `git` that it started: what a hook or a signing started can still run.
- **The commit doesn't lock your checkout.** It has an index of its own, so a hook that Flab stops leaves nothing behind there.
- **Each step is kept** with the conversation, when it begins and when it ends. One that Flab's stop cut off says so, and is never tried again by itself.
- **A look starts nothing.** It reads the repository as everywhere, writes nothing into it, and asks the remote and `gh`. Of the settings of the checkout, only the address and what signs you in counts.

**What you risk:** your hooks run files, and in a private copy those are the files that the agent wrote. A hook folder inside the repository, such as `.husky`, or a check that the hook starts, can be one of the agent's own. That is the same as committing its work in a terminal. The look says which hooks run, also those that are named in the settings of Git, and which of them are files of that folder. It also names what the repository sets about programs, the connection and credentials, such as its own `core.sshCommand`, a proxy or no check of who answers, and if the settings send a push to another repository than the one that the pull request is for. Each is one line, and only there when it is so. In "my folder", the agent could also have changed the settings of the repository, which your own `git` follows too.

#### What the settings of a repository can do to a push

The settings of the checkout count for a push, as for your own `git push`. Read in the source of Git 2.56.1 (`http.c`, `remote.c`, `connect.c`, `credential.c`, `transport.c`, `send-pack.c`). **Your own settings are yours:** only what stands in the repository, also in a file that it includes or in `config.worktree`, is refused for `http.*` or named.

| Setting | What it sets | What Flab does |
| --- | --- | --- |
| `url.<base>.insteadOf`, `pushInsteadOf` | Puts another address in the place of this one | Refuses if it changes this one, wherever it is set |
| `remote.<address>.*` (`pushurl`, `url`, `receivepack`, `proxy`, `vcs`, `mirror` …), a file `remotes/<address>` or `branches/<address>` | Git takes the address for the name of this remote | Refuses, wherever it is set |
| `http.curloptResolve`, `http.<url>.curloptResolve` | Another machine behind the same address | Refuses |
| `http.extraHeader` with a `Host` header | Asks the server for another site | Refuses |
| All other `http.*`, but `postBuffer` and an `sslVerify` that says yes | A proxy, no check of who answers, other certificates and keys, headers, cookies, redirects | Names |
| `core.sshCommand`, `core.gitProxy` | The program that connects, over SSH or `git://` | Names |
| `ssh.variant` | How SSH is told the port, so it can reach another one | Names |
| `core.askPass`, `credential.*` | Who is asked for credentials, who gets them, and under which user | Names |
| `protocol.*`, but `protocol.version` | Allows or forbids kinds of addresses | Names |
| `push.pushOption` | Asks the server to do more, which can be to merge | Names |
| `push.gpgSign` with `gpg.*.program` | A program signs the push | Names the program |
| `remote.<name>.*` of another name, `remote.pushDefault`, `branch.<name>.*` | Chooses the remote | No effect on a push to an address. The look shows the address of the chosen one |
| `protocol.version`, `push.default`, `push.followTags`, `push.recurseSubmodules`, `push.autoSetupRemote`, `push.negotiate`, `push.useForceIfIncludes`, `pack.*`, `transfer.*` | How and what is sent to the same address. Flab says the commit, no tags and no submodules itself | No effect |

#### One button, and one press

The bar above the conversation has one button, beside the one for the folder. It is there where something can be committed or has gone out, and it names what comes next: "Commit", "Push", "Open pull request", or "Pull request #7" with a dot for its checks. It only opens a dialog, and `Ctrl+K` has the same.

- **The dialog has the way from top to bottom:** Commit, Push and Pull request, each with where it goes. You choose how far this press goes, and the button says all of it, such as "Commit, push and open a pull request". Flab remembers how far you went last. What can't be done says why in the place of where it goes.
- **Everything is filled in:** the files, the message and the title from the conversation, the branch, and the text of the pull request from the agent's last answer, which the dialog says, because others will read it. You change what you like, and it stays there when you close the dialog.
- **The press is for what you saw.** Before each step after the first, Flab looks again. If the remote, its default branch or what Git starts isn't what you saw, also the content of a hook, and of a program's file if the command begins with its path, or if the push would send more than what was there and the commit just made, it stops there and says what it did.
- **It goes on when you close the dialog.** If a step fails, the dialog shows what Git, the hook or GitHub answered. What was done stays done, and the next press begins after it.
- **A pull request that is there** is the other half of the dialog: its checks, the failed ones first with their last lines, and its comments. The failed ones are ticked, comments aren't. "Send to the agent" puts what is ticked into the conversation as cards, with what you write.
- **What others wrote is text there.** It is never markup, and a link opens only if it is `http` or `https`.

#### One way out of a copy

There were two ways that did nearly the same: "Keep…" made a branch `flab/<name>` from a private copy, and a commit makes one too. **Now there is one.** "Commit…" in the head of the conversation leads to this dialog, and "A branch only" isn't in "Next step" any more.

- **Why the commit:** it has your name, your hooks and the files that you chose, and can go on to a pull request. Flab's own branch has none of these, and nobody could say when to take which.
- **Where Git can't make it,** because it doesn't know your name or a hook is against it, the dialog offers "Keep it as a branch": all files of the copy on a branch `flab/<name>`, in Flab's name and without hooks. So what an agent made never depends on a hook.
- **"Next step" makes what isn't Git's:** a work item, a run or a note. It is one press away in the dialog. A run from the files of the copy still begins at a branch of Flab's.

### In "my folder"

Flab makes no copy, no commit and no branch, and can't take anything back. It notes the commit and the changed files at the start. The screen shows what is different from the last commit. It can't tell your changes from the engine's.

Two conversations in "my folder" are allowed. Where you choose the place, and in "About this conversation", stands which other one works there. Flab can't keep them apart, just as it can't keep an engine apart from your editor.

### What you chose stays chosen

What you choose is for the product that it was chosen for, also before Flab has looked there. A file that you ticked is one of that repository, and never the one of the same name in another.

If nobody answers for a first message, the page sends it again by itself only while everything that it was chosen with is what it was: the place with its repository, folder, commit and files, the engine, the model and the mode. Otherwise it says what changed, keeps the message, and waits until you press "Send", which sends it with what the page shows then. If you change the words, the cards or the pictures after that, it is another message, which can begin a second conversation. The page says so, and tells you to look above first.

The page also sends the folder that it shows. The core never works there because of that: the folder is always the one that your settings name. If that is another one than the page showed, the core says both and begins nothing, and the page looks again.

It keeps its key, also after the page was opened again, so the core knows a message that had arrived. The core keeps what each conversation was asked for with: the place with its repository, folder, commit and files, the engine, the model, the mode and the workspace, as they came. It compares that, and not what became of it, because a default or the checkout can have moved on since. What the field [said about a mode](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own) that you didn't choose isn't compared either, because Flab can learn it between two tries. What it said at the first one counts.

| The same key comes with | What the core does |
| --- | --- |
| The same message, with its cards and [pictures](0061-a-conversation.md#pictures-in-a-message), and the same choices | Goes on with the conversation that is there. It starts its runner if none works on it, but not while a message is held. |
| Anything else, or the conversation is from a version of Flab that didn't keep this | Starts nothing and makes nothing. It answers with the id of the conversation that is there. |

On the second answer, the page says in which conversation the message had arrived and where that one works, and offers to open it. It opens nothing by itself, and the words stay in the field. Who presses "Send" after that wants a new conversation, so it begins one with what is chosen then.

"Send" waits for half a second when the choices or the files that would go along have changed, so nothing goes along that appeared only as you pressed.

### When there is no copy

| Case | What Flab does |
| --- | --- |
| The product isn't a Git repository, or has no commit yet | Says why, and offers "my folder" or an empty one |
| Its `.git` belongs to another folder, or the settings there name another one | Says why, and takes no other repository in its place ([0008](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing)) |
| The product has several repositories | You choose one. The first is the default. Yours stays chosen as long as the product has it. If it hasn't any more, the page says so, and you choose again where it works. If Flab can't look at yours, the others stay there to choose from. |
| Making the copy fails, for example in a partial clone | Shows what Git said. Your message stays in the field. |
| A large repository | Works. 50,000 files with 440 MB took 3.5 s, and as much space for each conversation ([experiment 25](../experiments/0025-what-a-conversation-needs.md)). The screen says that it's copying. |

### Three answers to a request

| Answer | What Flab tells the engine | How long it counts |
| --- | --- | --- |
| **Allow once** | Allow once | This request |
| **Allow … here** | Allow once, each time that [what it is for](#what-allow-here-is-for) comes | Until you take it back or delete the conversation. Also after a restart. |
| **No** | Reject once | This request |

Flab never chooses an engine's "always". If an engine offers no "once", or two of them, Flab says so and offers only "No".

**No limits and no sandbox.** Which requests come at all is up to the engine and its configuration ([0007](0007-acp-for-engines.md)). OpenCode asks about very little unless you set it up. How much is chosen [beside the model](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own).

### What "Allow here" is for

It is never wider than what both engines offer to remember themselves ([experiment 94](../experiments/0094-what-an-engine-offers-to-remember.md)), and wide enough that the next step of the same work doesn't ask. The core puts it into words, a short one for the button and the whole rule, so every place says the same.

The answers are "No", "Allow once" and, such as for `cargo test`, "Allow cargo test here". The last one leads, because a yes that lasts spares the next question. The whole rule stands directly above the answers: "Commands that begin with cargo test, for all agents of this conversation." It is there for as long as the button is, also on a phone, where nothing can rest on a button to read more. Only "Allow this command here" has none since 2 January 2027: it allows exactly the command that stands there, so the sentence said again what one just read, and it is the hint of the button. Every rule that is wider than what stands there keeps its sentence, and has to be seen before the button counts.

**The card says each thing once.** The folder of the conversation goes without saying, and another folder, or one that Flab doesn't know, is always said. "It also names" has only the files that the command doesn't show by itself, and those with something to say about them: that they are outside of the folder, lead somewhere else, or that Flab can't tell.

| Request | A yes is for | Such as |
| --- | --- | --- |
| **A command of a known program and part** | All commands that begin like this, in the conversation's folder or below | `cargo test`, `git commit`, `npm run lint` |
| **Changing a file in the folder** | Changing files there | |
| **Reading a file in the folder** | Reading files there. Neither engine asks for that unless you set it up. | |
| **Reading a web page** | That server | `https://docs.rs` |
| **Another command** | Exactly this command, with its folder and its other settings. Only the engine's `description` may differ, because a model words it anew each time. | `rm -r out` |
| **Another file** | Changing or reading exactly this file. The text may differ. | |
| **Anything else,** also moving and deleting | Exactly this | |

**A command is only "exactly this"** if a shell would do more with it than start this one program with these words, or if it can be used to run anything:

- `;`, `&&`, `||`, `|`, `&`, `$()`, backticks, `<`, `>`, a variable, a pattern such as `*`, or a second line.
- A program that runs what it is given, such as `bash -c`, `sh`, `python -c`, `env`, `xargs` or `sudo`. There is no list of these. There is a list of those that may be wider, and all others aren't on it.
- An option that names a program, a configuration, another repository or a file to write, or that gives code to run, and a path out of the folder. Such as `--config`, `--upload-pack` and `--output`, `--node-options` of npm, `-p:` of `dotnet`, and `-ldflags` of Go. The list has them for each program, and an ordinary option of a test stays covered.

It is also only "exactly this" if the request names a folder that isn't known to be the conversation's or below it. Claude Code, for example, doesn't say the folder of an agent below the main one. Flab goes by the folder that the request names.

**A file is only "exactly this"** if it is outside of the folder, or if a part of its path begins with a dot. Such files can hold secrets, or say what Git, shells and engines run.

- **What a yes is for is written down when the request comes.** A later Flab with other rules doesn't make an older yes wider.
- **"Exactly this" is compared in every character,** and the engine's tool has to be the same one too.
- A title is never enough. If the engine doesn't say which tool it is or what it was given, only "once" and "No" are offered.
- The paths of a request are meant to show where an agent works, and an engine can leave some out. So for files, what the tool was given has to name the same files. If it doesn't, everything has to be the same.
- **A path that leads elsewhere is asked for every time.** A path is compared as it is written, and the same text can come to lead somewhere else: a file or a folder is replaced by a symbolic link, or there is `..` in it. So when a request comes, the runner looks at every file and folder that it names. It looks from the folder that the request says the engine is in, too. If `..` is in one of them, if it begins with `~`, or if a part of it is a link, only "once" and "No" are offered, and nothing that was allowed before counts. It writes that down with the request. The way to the folder in which the engine works may have links, because that is your own.
- An answer also counts for other open requests that are the same. In OpenCode, one call outside the folder can ask twice, with equal requests: "Allow this here" answers both, and "Allow once" only the first ([experiment 28](../experiments/0028-writing-while-agents-work.md)).
- What you allowed counts for all agents of the conversation, as in the engines. An agent below the main one can ask too, and the question names it.

### What you see before you answer

All of it: the whole command or path, with hidden characters made visible, and the change to the file. The words of the engine are marked as such.

- No line is cut, however long, and every line of a change is there, wrapped.
- **The heading names the file,** if it is only one: "May Claude Code change `src/cart.js`?" All of its path is there, however long. Several files stand below it, each in its own line.
- **A path stands there once, from the folder of the conversation on.** Only a file that surely is in there is named so. One that is outside, or that a link or `..` leads out, keeps its whole path, and the card says that it's outside and where it leads. If nobody can tell, such as for `~` or a link to nothing, it says that, also for the folder of a command. A name that could pass for another place gets `./` before it. Every file that a request names is there, also a folder and a file in it, or a link and what it leads to.
- **What the settings of a tool mean is said in words,** such as "Every place in the file with this text changes, and not only one." Names that only the engine uses aren't there. A setting that changes nothing isn't mentioned. What a number means, such as the unit of a time limit, is said by the engine's own description in the runner. For an engine that Flab doesn't know, the number stands there as it came.
- **What Flab doesn't know is in sight,** under "With", with its name and its value as the engine sent them. Nothing is behind a press: nobody could tell from the outside whether it matters. A request to read or change a file by its whole path doesn't depend on the engine's folder (`cwd`), so the card leaves that out. Any other request can work in it, so there it stands.
- **The numbers of the lines are those of the file.** For that, the change has the whole file before and after, and each place that differs is drawn with one line around it, which says enough about where it is, since the numbers are there. Until January 2027 there were three, and a change of one line filled half of the window. A change that is only a part of a file has no numbers, and the card says that Flab doesn't know where it is. "No line break at the end" is there only if the last line is on the card and has none.
- **It takes at most half of the window,** and the rest scrolls. For as long as there is more, the text fades out above the answers.
- What can't be drawn, such as a picture, a sound or binary data, takes the "Allow" answers away, and the question says why. "No" stays.
- "Allow" counts only once all that is asked has gone through view, from its start to its end, in the card as it is laid out now. After any change of its size, its text or the room around it, such as with a phone's keyboard, this begins at the start again, and a text that changed is shown from there. Until then the buttons are pale, and one line says "Scroll to its end to allow it", or "Scroll back to what you passed to allow it" to somebody who is below what wasn't in view, such as after `Tab`.
- "Allow … here" also waits for its rule, in the same way. The rule is in sight and never only a hint: a short one at the right of the button, a longer one above the answers, as on a phone, where no pointer could ask for it. It is the button's description for a screen reader too.
- A press counts only if the card stayed the same while it lasted.
- That line lies over the text and takes no room, so the answers have the same height with and without it. A command that fits says nothing of this ([experiment 0107](../experiments/0107-the-line-that-kept-its-place.md), [experiment 0137](../experiments/0137-answers-that-keep-their-height.md)).
- **The same rule holds for the other questions about commands,** the one of a [tool's command](0016-named-commands.md#the-question-belongs-to-flab), the one of a connection, whose script is there in full, and the plan of "Keep it": what they are a yes to is there in full, and the yes waits for its end.
- The answers stay in sight while the text goes by, with "No" first. One question is shown at a time, each from its start. Where they are drawn is in [the architecture](../architecture.md#conversations).

**What is shown and what is decided are two things.** The runner looks where the files are once, as the request comes, and writes it down beside the request (`shows`). The request stays as the engine sent it, and what a yes counts for goes by that alone, with whole paths. A record from before has no `shows`: its paths are shown whole, and no setting is said in words. The rules are in the runner and in the adapters, so the page needs none for one engine ([experiment 132](../experiments/0132-an-approval-that-was-hard-to-read.md)).

**Known limit:** in a window that is both narrower than 760 px and lower than 480 px, such as a phone with its keyboard open, the question can take more than half. Half would be less than the answers and the first lines of a command.

**Known limit:** somebody who jumps to the end, for example with `End` or the browser's search, has not read the middle. The same is true of anybody who scrolls fast, and of a scroll by a script or a screen reader: Flab takes what goes by as read. The card checks the height that is in view, and not the width. While somebody has zoomed in on the page with two fingers, the sides of a line can be out of view, and they move sideways themselves. If the width had to be in view too, somebody who stays zoomed in might never get to "Allow".

**The question is in two places,** above the field where you write and under "needs you". Both are drawn by Flab and not by a tool ([0057](0057-the-field-is-flabs.md)). The first answer counts.

**Questions of the engine** (`elicitation/create`) work in the same way. Flab announces forms, but not opening pages. A form shows who asks. "Skip" declines. OpenCode ends its turn then, as after "No".

### Waiting, and after an answer

**It waits as long as it has to,** also with the page closed or `flab serve` stopped. The runner holds the engine and has no time limit. The engine isn't ended for being idle in that time.

**Instead of "No"** you can write in the field what to do instead, and send it: that is a "No" with your message. Flab sends it when the turn has ended, because OpenCode ends its turn then. The screen says what the engine did, not what we expect: "The engine stopped here" appears only if it did.

**What is recorded:** the request as it came, your answer with who gave it, and for each use of a remembered answer, which one it was. The conversation shows it at the step. "About this conversation" lists what you allowed, with "Ask me again".

| What goes away | What happens to an open request |
| --- | --- |
| The page or `flab serve` | Nothing. It is still open. |
| You press "Stop" | Flab answers `cancelled`, as ACP asks, and the turn ends |
| The engine ends, or the computer restarts | It can't be answered any more. The conversation says so, and your next message starts a new turn. |
| You answer twice, or from two pages | The second one gets "already answered" and changes nothing |

## Alternatives

| Option | Why not |
| --- | --- |
| **Out of your computer** | |
| Let the agent push and open the pull request | It has your rights already, if you let its command run. A button that it can press too would make that the normal way, without you seeing what goes where. |
| Commit in the private copy, and bring the commit over | No hooks of yours would run there, and what the engine committed and removed again would come along |
| Ask before every step, and again to confirm | The press is the yes. What it does is in view before it. |
| A GitHub connector that can also write | A connection has to be set up and allowed first, and `gh` is signed in already ([0070](0070-providers-and-connections.md)) |
| Merge from Flab | The host's own page does it, with its rules |
| **The place** | |
| Your folder as the default, as in a terminal | The engine and you would change the same files, and nothing can be taken back |
| Take uncommitted files along without asking, as Codex does | A new file can be a secret or 2 GB of data |
| Leave them out without a word | The engine would talk about code that you no longer have |
| Start from the main branch on the server, as Claude Code does unless you change it | It needs the network, and it isn't what you are looking at |
| Copy the whole folder, ignored files included | Gigabytes of packages, secrets, and nothing to compare with |
| Link `node_modules` to yours | An `install` in the copy would change your folder |
| A script in the repository that Flab runs by its name, as some tools do | Whoever writes the repository would choose what runs on your computer |
| Commands for conversations only | A run would work in another copy than a conversation, and its checks would fail on what isn't installed |
| One yes for the product that lasts when the commands change, as for a tool | These run without anybody choosing to run them, so a pulled change would run at your next message |
| Go on by yourself after a failed command | The agent would work in a copy that nobody can rely on, and spend time finding out |
| Move a conversation between your folder and a copy, as Codex can | ACP ties a session to its folder. Starting a new one with a summary gives the same. |
| Refuse a second conversation in "my folder" | Flab would forbid what it can't prevent in your editor or terminal |
| A copy of your Flab repository, and a branch of it | Flab reads products, tools and drafts from the folder, so nothing would show until you merge |
| Let the agent write definitions through Flab's operations | More operations, and it can write the files already. `flab check` says what is wrong. |
| Fewer questions in an ordinary conversation while it makes a tool ([Only Flab](#only-flab), not built) | It has your files and commands. Which call is for the tool and which isn't would be a guess. |
| A second model that judges each request | Others say themselves that it is no security boundary, and nobody could say why it said yes |
| **What is allowed** | |
| Pass on the engine's "always" | In OpenCode it allowed another command too, in every later session |
| Only the same request in every character, as until 29 December 2026 | `cargo test` for one package and then for another asked twice, and so did each file of a change. Who is asked all the time says yes without reading ([security](../security.md#walls-before-questions)). |
| A whole program, such as all `git` commands, as OpenCode offers for some | `git -c` and others run any program. A pattern looks narrow and isn't. |
| Whatever the engine offers with each request | Claude Code offers `cargo test` for `cargo test > file`, and OpenCode every command of `python3`. The narrower of the two is easy to say in a few words. |
| `make test` with other arguments, as both engines offer | An argument of `make` can replace each program that it starts, and one of `just` can name another recipe. The same `make test` is asked about once anyway. |
| Remember for a product or for ever | That is what the engine's own configuration is for |
| Answer "No" when nobody comes, after a time | In a conversation you are there, or you come back. Runs reject by themselves, because nobody watches them. |
| Let the conversation tool draw the buttons | A tool could show one command and allow another |

## Consequences

- A conversation that only asks questions gets a copy too. Flab can't know beforehand, and most copies take well under a second.
- Changes that you make in your checkout later don't reach the copy.
- `git add` runs the filters that you have in your own settings, such as Git LFS, as it does when you use it. A file with a filter that only the repository's settings name [stays here](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing), and the list says why.
- What is in a submodule stays behind, as in runs. If there are files that no commit of it has, “Next step” says so and Flab makes no branch; looking at the copy and removing it work as always ([0008](0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result)).
- Copies need space. The list of conversations shows how much, and you can remove the copy and keep the text ([0061](0061-a-conversation.md)).
- Runs don't read `.worktreeinclude`. That would make their result depend on files that nobody recorded.
- **What you risk with "Allow here":** a command that you allowed can do something else the next time. `cargo test` and `npm run lint` run what the files say, and the agent can change these files. In the terminal of both engines it is the same. A path inside of a command can also have become a link.
- Flab looks when the request comes, and the engine acts later. A link that is made in between is followed.
- If a folder above your home is itself a link, files outside the conversation's folder are asked for every time.
- Where a path leads is said as it was when the request came. The same is true of the file in a change.
- A command with a pipe, a second command or a redirect asks each time that it differs. Both engines are wider there.
- An engine that waits keeps its memory, about as much as we measured in [experiment 25](../experiments/0025-what-a-conversation-needs.md).

## See also

[0008](0008-one-runner-per-run.md) · [0014](0014-isolated-tools.md) · [0016](0016-named-commands.md) · [0031](0031-operations-for-agents.md) · [0100](0100-claude-code-through-an-adapter-of-flabs-own.md) · [Experiment 5](../experiments/0005-private-git-copy.md)
