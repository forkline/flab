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

### A branch that somebody else may have written

A run can also begin at a commit that your repository doesn't have: [Check it here](../plans/wave-4-work-everywhere.md#4-check-it-here). You see what it changes before anything of it runs, so getting it may not run anything either.

- **It goes into a private repository like that of every run,** which borrows your objects, and it never gets into yours. There is no working copy until you press. So a hook, a filter, a link or a submodule of the branch is only a name in a list. The run takes this repository into its folder, as `fetched.git`.
- **Your checkout is asked, and nothing is written there:** which remote is this repository, and how you sign in. The address is compared as in [0103](0103-a-repository-is-an-address.md), after `insteadOf`, and a host that only your SSH settings know is looked up with `ssh -G`. Only `https` and `ssh` are allowed, also for where a server sends Git next.
- **Of your Git settings only those for signing in count:** `core.sshCommand`, `ssh.variant`, `http.*` and `credential.*`, with the values that they have in that checkout. So nothing in them makes a fetch prune, get submodules or start something else. They go to Git in variables, because every user of a computer can read the arguments of a program.
- **Nothing asks a question.** Git, SSH and the program with your passwords are told not to. If you would have to answer something, Flab says so, and you sign in once in a terminal.
- **It gets two refs and nothing around them:** the wanted one, and the default branch of that repository, so that the difference is what the branch adds. Your own checkout may be weeks behind. No tags and no submodules. A ref is `refs/heads/…` or `refs/pull/<number>/head`, is checked as Git does it, and stands after `--end-of-options`.
- **Everything has an end,** because whoever wrote the branch chose its size: 1 GB and five minutes for a fetch, a minute and 50 MB for each question about it. A few hundred bytes can stand for millions of files, so Flab counts them before it compares anything. A few thousand can also stand for gigabytes in the memory of Git, so it may take 600 MB at once for one thing, for two things at a time. Flab stops only `git fetch`, and the helper that puts together what came would go on without an end. So the system ends every process of these commands after twice their time in work.
- A result on top of such a commit is a branch in your repository, as always. Then the commits below it come along, because a branch needs them.

### Flab stops only what it started

- Flab stops only its own direct child, through the handle it got when starting it.
- No `pkill`, `killall`, `kill -1` or process-group signals in code, tests, scripts or commands.
- Flab doesn't search the system for processes.
- Never switch off a protection to see whether a test notices.
- Crash tests run only in a disposable container with its own process space, and wait until V3.

[AGENTS.md](../../AGENTS.md) repeats these rules for everyone who works on Flab.

## Alternatives

| Option | Why not |
| --- | --- |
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
- Git LFS hasn't been tested, and submodules only in the cases above.
- A checkout that is a partial clone doesn't have all objects, and Flab doesn't get the others. So looking at a branch can fail there.
- What the size and the memory limits don't say is how large the files are once they are written: a small branch can fill the disk when its working copy is made. That is after your press, like all that its code can do.
- A server that sends names of branches without an end is stopped after a minute, but Git holds them in memory until then. It is the server of your own remote, and not of whoever wrote the branch.
- A program for passwords that opens a window although it is told not to would still do so. The time limit ends the wait.
- **Open:** a process that an engine left behind keeps running, and Flab doesn't clean it up. After a real crash it could still be writing when the run resumes. V3 has to solve this.
- Crashes are simulated today by cutting the record after every event.

## See also

[Tech stack, runners](../stack.md#runners) · [Factories, results](../factories.md#results) · [0012](0012-record-before-acting.md) · [Experiment 1](../experiments/0001-interrupting-an-engine.md) · [Experiment 5](../experiments/0005-private-git-copy.md) · [Experiment 7](../experiments/0007-stopping-the-runner.md)
