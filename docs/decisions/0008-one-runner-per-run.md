# 0008. A run has its own runner process and a private copy, and Flab stops only what it started

**Accepted** on 23 December 2026. How a branch from elsewhere gets here came on 25 December 2026.

## Context

We interrupted OpenCode during a 10-second command. The command survived only when the process holding the agent survived ([experiment 1](../experiments/0001-interrupting-an-engine.md)). With ACP, that process is the client. If the core were the client, every restart or upgrade of the core would lose running work.

A run must not disturb the repository you're working in. A linked Git worktree looks like the obvious choice, but it shares the stash, the branches and the configuration of your repository. We confirmed that `git stash` inside one changes your own stash ([experiment 5](../experiments/0005-private-git-copy.md)). The result also has to reach you without Flab deciding to merge anything.

On 23 December 2026 a sandbox test ran `kill -9 -1` on a developer's machine, first inside the sandbox and then with the sandbox switched off, to see whether the test noticed. The second run ended every process of that user, including the desktop session and a CI container. The code of that time also searched the whole system for processes that belonged to a run, and signalled process groups.

## Decision

### Its own runner process

- Each run gets a small process of its own, the runner. It starts the engine, holds the connection, runs the checks and writes everything to disk.
- The core starts runners and finds them again after a restart. It asks a run to stop only through the run's own cancel request. A cancel waits two minutes for the runner to stop. After that it says so and leaves the runner alone, still asked to stop: Flab forces no process that it didn't start.
- A run folder has a lock, so only one runner works on it. State isn't concluded from the lock alone. See [Runners](../stack.md#runners).

### A private copy, and a branch as the result

- Each run gets a bare `--shared` clone without a remote, and its working copy comes from that clone.
- Uncommitted changes are included only if you say so.
- A run that ends in `done` leaves its result as a branch in your repository, such as `flab/fix-receipt-rounding`. Flab never merges, never pushes and never touches your checkout.
- An existing branch is never overwritten. If the branch can't be created, the run asks.
- A repository or a worktree that a worker made inside the copy would reach the branch as a link, without its files. So the stage stops before its checks, and the run asks. The question names the folder, where its files still are, and what to do: without its `.git`, they become part of the result.
- A submodule that the start commit has may be moved to another commit, and the branch gets that. If only the copy has the commit, meaning that neither a branch fetched into the submodule nor a tag of it reaches it, the stage stops the same way: push the commit, or check out the one that the submodule had. Tags count because a submodule is often on a release that no branch has.
- Files of a submodule that aren't committed there don't reach the branch, so the stage stops the same way and names some of them. So do the delivery of a result and a branch of a conversation. Only what would make a result is stopped: a stage whose engine or command didn't end well, a look at a copy, its diff and its removal go on as before. A look at a copy says it as a note, and a removal names the folder before it asks. Ignored files don't count. Flab compares with a Git folder and an index of its own, so nothing that the submodule's configuration says is started.
- A run that fails keeps its diff in Flab. A successful run without changes leaves no branch.
- Commits that a worker made are kept. Flab adds one for uncommitted work.

**What prepares a copy is part of the run.** The commands that the product names [to prepare a private copy](0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy) run in each new copy of a run, once a person has allowed them, and the run records them with their time limit. Without that yes, no run of the product starts.

### A branch that somebody else may have written

A run can also begin at a commit that your repository doesn't have: [Check it here](../plans/wave-4-work-everywhere.md#4-check-it-here). You see what it changes before anything of it runs, so getting it may not run anything either.

- **It goes into a private repository like that of every run,** which borrows your objects, and it never gets into yours. There is no working copy until you press. So a hook, a filter, a link or a submodule of the branch is only a name in a list. The run takes this repository into its folder, as `fetched.git`.
- **Your checkout is asked, and nothing is written there:** which remote is this repository, and how you sign in. The address is compared as in [0103](0103-a-repository-is-an-address.md), after `insteadOf`, and a host that only your SSH settings know is looked up with `ssh -G`. Only `https` and `ssh` are allowed, also for where a server sends Git next.
- **Of your own Git settings only those for signing in count:** `core.sshCommand`, `ssh.variant`, `http.*` and `credential.*`. So nothing in them makes a fetch prune, get submodules or start something else. They go to Git in variables, because every user of a computer can read the arguments of a program.
- **Of the settings of the checkout, only the file with a key counts:** `core.sshCommand` with exactly `ssh -i <file>`, also with `-o IdentitiesOnly=yes`, because many people have a key for each repository. The file has to exist, with an absolute path or one that begins with `~/`. Flab takes only that path and writes the command itself, always with `IdentitiesOnly`, so no shell gets words from the checkout. No other command counts, and no program for passwords, proxy or certificate. Flab names what it didn't use, without the values, because they can be secrets: in the look, in the plan for a folder, and when signing in fails. The place for them is your own settings, with `git config --global`.
- **Nothing asks a question.** Git, SSH and the program with your passwords are told not to. If you would have to answer something, Flab says so, and you sign in once in a terminal.
- **It gets two refs and nothing around them:** the wanted one, and the default branch of that repository, so that the difference is what the branch adds. Your own checkout may be weeks behind. No tags and no submodules. A ref is `refs/heads/…` or `refs/pull/<number>/head`, is checked as Git does it, and stands after `--end-of-options`.
- **Everything has an end,** because whoever wrote the branch chose its size: 1 GB and five minutes for a fetch, a minute and 50 MB for each question about it. A few hundred bytes can stand for millions of files, so Flab counts them before it compares anything. A few thousand can also stand for gigabytes in the memory of Git, so it may take 600 MB at once for one thing, for two things at a time. Flab stops only `git fetch`, and the helper that puts together what came would go on without an end. So the system ends every process of these commands after twice their time in work.
- A result on top of such a commit is a branch in your repository, as always. Then the commits below it come along, because a branch needs them.

### The settings of a folder start nothing

A folder that Flab works with has settings of its own in `.git`. They belong to the folder, and what Flab does there shouldn't depend on them. So Flab's Git goes by your own settings, and by a short list from the folder. There is one exception: when you press "Commit" or "Push" for a conversation, Git does what your own `git` would, with the settings and hooks of the repository ([0055](0055-where-a-conversation-works.md#out-of-your-computer)).

- **Flab finds the repository itself** ([`git/view.rs`](../../crates/flab-runner/src/git/view.rs)): the folder that has a `.git`, or else the next one further up. `core.worktree` may name only the folder that is there already. A `.git` file may lead only to a Git folder that says that it belongs here, as those of a linked worktree and of a submodule do. If something is wrong with it, Flab says so and doesn't take a repository further up in its place. The rules for `safe.directory` are Git's.
- **Work goes back only to the repository that it began in.** A new folder in a repository looks the same as one whose own `.git` is gone, so the look says which repository it found. Before Flab makes a branch, it compares the repository with the one that the private copy borrows from, and a copy needs the commit that it is to begin with.
- **Git never gets the settings of the folder.** Flab reads them as a text, without the files that they include, and gives Git a small folder of its own instead, with the harmless ones: how lines end and which files are ignored, whether upper and lower case differ, who commits, the addresses of remotes. This is a closed list, so a setting that a later version of Git gets has no effect. The commits and branches in this folder are links to the real ones. What Git writes goes into your repository, with Git's own locks.
- **Your own settings count as everywhere.** A filter that you set up for yourself, such as Git LFS, works. `.gitattributes` and `info/attributes` choose which of *your* filters a file goes through, and can't add one.
- **A filter that only the folder names doesn't run, and Flab says so.** Nobody can tell then whether such a file has changed, so it's in the list with this reason, and it can't be taken into a copy or changed by Flab. To use the filter, name it in your own settings, with `git config --global`.
- **What else doesn't count, where you may look for it:** the folder's `lfs.*`, `remote.*.pushurl`, `remote.*.fetch`, `branch.*`, `core.abbrev`, and settings that only make Git faster.
- **The commit is yours, and the log is Flab's.** A commit that Flab makes has your name, also one that only this folder sets. In the log of a branch (`git reflog`), Flab's changes have the name `Flab <flab@localhost>` and the word `flab`, and no title or name of a branch. What changed is in the commit.
- **Nothing is fetched by the way.** If an object is missing in a partial clone, the command fails. If all that it needs is there, it works.
- **Flab looks into a submodule by itself,** with the same rules, because `git status` would go by the settings there. Each command that compares files has `--ignore-submodules`, or isn't started.
- **Every command has an end,** after five minutes at most.
- **One place starts Git** ([`git/start.rs`](../../crates/flab-runner/src/git/start.rs)). A test reads the source and fails if anything else does.

Before and after it writes, Flab looks whether the folder still has the same repository.

What you can notice in an unusual repository: settings in an included file have no effect; replaced commits (`git replace`) and grafts are shown as they really are; a repository in a format that Flab doesn't know is refused; one where a link is on the way to what Flab writes, such as the objects, the branches or their logs, can be read, but Flab writes nothing there.

It costs about 2 ms for each time that Flab looks at a folder, also in a large repository ([experiment 158](../experiments/0158-git-without-the-settings-of-a-folder.md)).

### Flab stops only what it started

- Flab stops only its own direct child, through the handle it got when starting it.
- No `pkill`, `killall`, `kill -1` or process-group signals in code, tests, scripts or commands.
- Flab doesn't search the system for processes to stop them. It reads their list only to name what still runs from a terminal that was closed, and signals nothing that it finds so ([0110](0110-a-terminal-is-a-part-of-flab.md)).
- Never switch off a protection to see whether a test notices.
- Crash tests run only in a disposable container with its own process space, and wait until V3.

[AGENTS.md](../../AGENTS.md) repeats these rules for everyone who works on Flab.

## Alternatives

| Option | Why not |
| --- | --- |
| **The settings of a folder** | |
| Switch off each setting that can start something, with `-c` | A short list of what counts is easier to keep right than a long list of what doesn't. |
| Leave the settings of the folder out altogether | Files would appear as changed, because of line ends or the mode of files. |
| **The runner** | |
| The core holds every engine | A restart or an upgrade loses all running work. |
| Attach to a long-lived engine server | Only possible with some engines, and Flab would depend on a process it doesn't control. |
| **The copy and the result** | |
| A linked worktree | Shares the stash, branches and configuration with your repository. |
| A full clone | Slow and large for big repositories. |
| Apply the change to your checkout | It could overwrite what you're doing. |
| Open a pull request automatically | It changes something outside. It will be an explicit stage, once there is a connector. |
| **A branch from elsewhere** | |
| Fetch into your repository | It would change your `.git`, could run your hooks, and leaves the commits of a stranger there. |
| A new clone of that repository | Slow, and it has nothing that your checkout has already. |
| All of your Git settings | A fetch does what they say: prune, get submodules, start a program. |
| None of them | Many people couldn't sign in. |
| The settings of the checkout for signing in, too | How you sign in is your own choice, so it belongs in your own settings. |
| Nothing at all of the checkout | Who has a key for each repository would have to set it up again. |
| Check what is fetched with `fetch.fsckObjects` | Old repositories have small mistakes, and couldn't be looked at any more. A checkout refuses the dangerous names by itself. |
| **Stopping** | |
| Keep crash tests on developers' machines, more carefully | The damage from one mistake is too large for what the tests prove. |
| Find leftovers by an inherited variable | It works on Linux, but signals processes that Flab holds no handle for. |

## Consequences

- The core can be restarted or upgraded while runs continue.
- The runner is also the natural place for running work on another machine.
- A short overlap of two runners is possible, because a lock can outlive its owner for a moment.
- The private copy borrows objects from your repository. If the starting commit becomes unreachable and is garbage-collected, the copy breaks.
- A tag that a worker made in a submodule can't be told from a fetched one: both are the same kind of file, and Flab has no network to ask. A commit that only such a tag reaches gets through, and the branch names a commit that nobody else has.
- Without the submodule's configuration, a file that only a filter or a line-ending setting of that repository makes equal to its commit counts as changed.
- Git LFS was tried once by hand ([experiment 158](../experiments/0158-git-without-the-settings-of-a-folder.md#git-lfs)). Your own files go into a copy and come back. Of a file that an engine makes, the branch has only the pointer, and the content stays in the copy.
- Submodules have been tested only in the cases above.
- A checkout that is a partial clone doesn't have all objects, and Flab doesn't get the others. So looking at a branch can fail there.
- What the size and the memory limits don't say is how large the files are once they are written: a small branch can fill the disk when its working copy is made. That is after your press, like all that its code can do.
- A server that sends names of branches without an end is stopped after a minute, but Git holds them in memory until then. It is the server of your own remote, and not of whoever wrote the branch.
- A program for passwords that opens a window although it is told not to would still do so. The time limit ends the wait.
- **Open:** a process that an engine left behind keeps running, and Flab doesn't clean it up. After a real crash it could still be writing when the run resumes. V3 has to solve this.
- Crashes are simulated today by cutting the record after every event.

## See also

[Tech stack, runners](../stack.md#runners) · [Factories, results](../factories.md#results) · [0012](0012-record-before-acting.md) · [Experiment 1](../experiments/0001-interrupting-an-engine.md) · [Experiment 5](../experiments/0005-private-git-copy.md) · [Experiment 7](../experiments/0007-stopping-the-runner.md)
