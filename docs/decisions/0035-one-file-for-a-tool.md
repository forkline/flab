# 0035. One file describes a tool, Flab builds it in a process of its own, and loads it as you save

**Accepted** on 23 December 2026

## Context

Flab's own tools had a `tool.json`, and the docs showed an `extension.yaml`. A tool also said its own name in that file, such as `flab/run-list`. That was fine while all tools came with Flab. Now Flab reads tools from your Flab repository, and they can be written by other people or by an agent.

A simple tool is an `extension.yaml` and a `main.ts`. Flab has to turn that and `@forkline/flab-tool` into a page, without Node and without `npm install`. Flab is one program, so whatever builds it is inside. A build must not reach outside the tool's folder, and must not take Flab down with it.

Factories are read from a commit, because a run has to know exactly what it ran. A tool is different: you change a line, and want to see it. Editors save in several steps, and code is broken most of the time while you write it.

## Decision

### One file, and the folder is the name

**Every tool has an `extension.yaml`, Flab's own ones too.** `tool.json` is gone. The same reader checks it as factories and products. [Extending Flab](../extensions.md#extensionyaml) has the fields.

- **Only `kind` and `title` are needed.** A tool that declares nothing can read nothing. A tool with code may read what it follows and what it saves without naming it in `reads`, and Flab still shows you that it does ([0017](0017-tools-communicate-through-flab.md)).
- **A field that Flab can't use is a mistake, with a message that says so.** It is never ignored in silence.
- **`requests` is what a tool may ask for.** `actions` is for the actions that an extension adds. In code it is `flab.request(...)`, so the words are the same.
- **The folder is the name.** Flab puts `flab/` in front of its own tools and `local/` in front of yours. A tool can't say what it is called, so it can't pass for another one or read what another one stored.

**Two tools with one name:**

| Where | What happens |
| --- | --- |
| One of Flab's and one of yours | Both are there, as `flab/run-list` and `local/run-list`. Yours doesn't replace Flab's, unless you made it with "Make your own copy" ([0015](0015-three-ways-to-make-a-tool.md)). |
| Your Flab repository and a folder given with `--tools` | The one in your Flab repository counts. The other one is shown with a problem. |
| The same title | Both work. Commands and lists also show the folder. |

### Where Flab found a tool says whose it is

**Whose a tool is depends only on where the core found it.** Flab's own tools come from inside `flab`, and all others are yours.

For a tool that didn't come with Flab, the shell also asks before `flab/run.answer` and `flab/run.resume`. It shows the run's title, the question, the answer and the message, as Flab knows them, and says which tool asks and which folder it is in. If the run doesn't wait for that answer any more, it is refused without asking you. Flab's own viewer still answers right away, because you just pressed the button that says so. [0014](0014-isolated-tools.md) has what the shell asks for every tool.

### Flab builds a tool with rolldown, in a process of its own

- **[rolldown](https://rolldown.rs), as a Rust library.** It puts everything into one file, leaves out what isn't used, respects what `@forkline/flab-tool` says about side effects, and makes a source map. [Experiment 17](../experiments/0017-building-typescript-in-rust.md) has the comparison.
- **Flab decides which file an import means,** not rolldown. Flab answers every import itself, so rolldown never opens a file. An import can be a file of the tool, also in its subfolders, or the library that comes with this Flab. A path above the tool's folder, a full path, a web address, a hidden file and a link that leads out are mistakes, with file and line. So is a package.
- **Each build is a process of its own,** which is `flab` itself. It reads files, and runs nothing from the tool: no scripts, no plugins, no settings files.
- **It has limits** of time, memory, files and size, which [Extending Flab](../extensions.md#what-flab-reads) lists. Flab stops it through the handle it got when starting it ([0008](0008-one-runner-per-run.md)).
- **A tool that uses a framework brings its own result in `dist/`.** If there is no `main.ts`, Flab serves `dist/index.html` and what is next to it. Flab never runs that build.
- **The types aren't checked.** Flab removes them. Your editor or `tsc` checks them.

### Flab reads tools as you save them

**Tools are read from the files as they are now, not from a commit.** A tool that you haven't committed works. A tool never decides how a run goes, so no record depends on its version. If you go back to an older commit, you get the older tool.

**Flab looks, and doesn't wait to be told.** While a page is open, it compares the files of each tool ten times a second. Without a page it does nothing. It waits until a save is complete before it builds. [From a save to the page](../extensions.md#from-a-save-to-the-page) has the steps.

**The last version that worked stays open** when a build fails, and the panel shows the mistake with its file and line. That version is in Flab's data folder, so it is also there after a restart. It includes its `extension.yaml`: while your new file has a mistake, the old one says what the tool may do.

What the tool stored is never deleted, also when its folder is gone.

### Files of your tools need a key in their address

Anyone on this computer, and any web page you visit, can load what Flab serves without a key ([0027](0027-signing-in-a-page.md)). Flab's own tools are public, but yours may not be. The core gives a signed-in page a key for each tool, and the page puts it into the random host name of the frame. So a frame can load its files, and nobody else can. A tool can see its own key, which opens only its own files.

## Alternatives

| Option | Why not |
| --- | --- |
| **The file** | |
| Keep `tool.json` for Flab's own tools | Two formats, and ours would not use what others have to use |
| Ignore fields that Flab doesn't know | You would wait for a command that never runs |
| `actions` for what a tool may ask for | The same word would mean two things, since extensions add actions |
| A `name` in the file | It can differ from the folder, and it can lie |
| Your tool replaces Flab's if the folder has the same name | A folder that you copied from somewhere could take the place of the run viewer without a word. "Make your own copy" makes such a copy on purpose, and can then say so. |
| Trust a tool after you approved it once | You approve what it does today, and it changes with the next save |
| A field such as `trusted: true` | It would be the tool that says it |
| **The build** | |
| [oxc](https://oxc.rs) | Reads and changes single files, and has no bundler. rolldown is built on it. |
| [swc's bundler](https://swc.rs/docs/usage/bundling) | Its own documentation says that it will be dropped. It keeps the unused parts of the library: 158 KB instead of 34. |
| [esbuild](https://esbuild.github.io) as a second program inside Flab | Half the size, and the most mature. But its command line reads any file that an import names, and only its JavaScript and Go interfaces can change that. Flab would also have to unpack a program and run it. |
| No bundler: serve each file, with the types removed | Every tool would load the 26 files of the library, one after the other. There'd be no removing of unused code. |
| Build in the core's own process | Faster by a few milliseconds. But a file with a hundred thousand brackets would end Flab, and a build that never ends couldn't be stopped. |
| A program of its own for the builds | It would avoid the changed copy of a library (see below). But Flab is one program. |
| **Loading** | |
| Read tools from the latest commit, as with factories | You would have to commit to see a change |
| The system's file events (`inotify`) | They can be lost, they work differently for network folders and containers, and every editor makes others. Comparing would be needed anyway. [0012](0012-record-before-acting.md) decided the same for runs. |
| Look only when somebody asks | The page would have to ask all the time |
| Replace parts of the running tool (hot module replacement) | State from old code in new code gives errors that aren't in your files. A tool opens in a tenth of a second. |
| Show the error instead of the tool | You lose what you were looking at with each typing mistake |
| Keep the last version in memory | A restart with a mistake in a file would leave you without the tool |
| Require the page's key for a tool's files | A frame can't send it, and a tool must never see it |

## Consequences

- Answering from your own tool takes one click more. You can still do everything with it.
- `connect<...>()` uses the same words as the file: `inputs` and `selects`.
- What a tool may read isn't approved separately. It can read any run, but has no network to send it anywhere ([0014](0014-isolated-tools.md)). The Tools workspace shows what each tool may read and ask for.
- A tool that you received with `git pull` runs in your open page without asking. It is isolated, and it can't do more than its `extension.yaml` says. Commands need an approval of their own ([0016](0016-named-commands.md)).
- The key of a tool stays the same until the token of the data folder changes.
- From saving to seeing it takes about a fifth of a second (211 ms), and a mistake shows after three quarters (778 ms). Looking at 22 tools with 1,044 files costs 2.9 % of one processor while a page is open, and nothing without one ([experiment 17](../experiments/0017-building-typescript-in-rust.md)).
- The program grows from 17.6 to 40 MB, both without the names of functions, and has about 200 more libraries to compile. A clean release build takes 107 seconds instead of 61 (experiment 17).
- **One library is a changed copy.** rolldown turns on a feature of `serde_json` for the whole program, and then Flab silently loses the cost that an engine reports. A test caught it. `vendor/` has `rolldown_common` without that feature, with one line changed. Every update of rolldown has to look at this again.
- Flab needs Rust 1.98 or later to compile.
- rolldown's Rust interface has no promise to stay the same. Only the crate `flab-build` uses it, and its version is fixed.
- A tool can't import packages. That is on purpose for now: Flab would have to download them, or read `node_modules`.
- Every tool contains its own copy of the parts of `@forkline/flab-tool` that it uses, as of the last build. After an update of Flab, all tools are built again.

**Still open:**

- An editor doesn't find `@forkline/flab-tool` in your Flab repository, so it can't check types there. An agent that makes a tool gets the source of the library, but nothing checks the types for it either ([step 7](../plans/wave-3-extensions.md#step-7-loading)).
- Not tested: macOS, a Flab repository on a network drive, a computer with a slow disk, and a tool that is near the limits while others are edited (experiment 17).

## See also

[Extending Flab](../extensions.md#your-first-tool) · [Tech stack](../stack.md#tools) · [0014](0014-isolated-tools.md) · [0015](0015-three-ways-to-make-a-tool.md) · [0017](0017-tools-communicate-through-flab.md)
