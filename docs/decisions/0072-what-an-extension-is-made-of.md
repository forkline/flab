# 0072. Extensions are TypeScript or WebAssembly, talk with Flab in lines of JSON, and are added with one click

**Accepted** on 24 December 2026: the contract, the formats, what they can reach, the Rust library, and how extensions are added, trusted and shared. What is downloaded, and the way from the author to you, are still **proposed**. · Built are the contract, TypeScript, WebAssembly and the Rust library ([step 25](../plans/wave-5-living-in-it.md#step-25-extensions-in-typescript-and-webassembly)); `send` came with [0084](0084-forkline-on-the-map.md). Of adding, the core and the command line are built, from an address and from a folder ([step 24](../plans/wave-5-living-in-it.md#step-24-sharing)). So are its pages on Flab's page. So are the core, the command line and the page of sharing. The list isn't.

## Context

Flab lives from what people build with it, and there is no way yet to use an extension of somebody else, or to give yours away. A first, strict proposal was safe, and few people would have used it. Checking what is shared is the work of the place that shares it, and not of everyone who wants to try a tool.

A tool is a web page, and Flab builds its TypeScript without Node ([0035](0035-one-file-for-a-tool.md)). Everything without a page, such as a connector, was a command: Flab's two connectors were Bash and needed `jq`, and `curl` or `gh`, which have to be installed first, and Bash is different on macOS. That is a poor start for something that should work with one click.

**Agents write most of the code now.** So it matters less how hard a language is to write. What stays hard comes after: building for each system, delivering, starting fast, using little memory, and knowing what it can reach. The formats are chosen for that, and both kinds of sandbox were measured in [experiment 50](../experiments/0050-connectors-in-typescript.md).

**What extensions and Flab say to each other can never break.** A compiled extension that somebody shared stays as it is, and nobody builds it again. So it is small, and most of it is the format that connectors had already ([0070](0070-providers-and-connections.md)). The [earlier design](../research/earlier-design.md#the-20-decision-records) wanted the same: plain messages over input and output, and formats that exist without the tool that invented them.

## Decision

### The contract

**The contract is the core, and no language is.** An extension without a page, a connector now and a checker later, gets settings, asks Flab for things, and gives records of a known kind, in versioned, plain messages. TypeScript is the default that Flab documents, not the definition.

**It is lines of JSON, and this is version 1.** Flab writes to the standard input of the extension, and the extension writes to its standard output. [The lines of the contract](../extensions.md#the-lines-of-the-contract) has every line and field. Nobody has to write them by hand: a library for each language offers `fetch`.

**The extension asks Flab for everything.** A question is `fetch` (a request to a server), `run` (a program) or `send` (the one request that a person pressed a button for). Flab makes every request, to the servers that the extension names and to no others ([0075](0075-where-typescript-runs.md)). The extension has no network of its own, if it isn't a program that the person trusts.

What can't change later:

- **There will never be another line** than a thing of the kind, `count`, `note`, `problem` with `todo`, and `ask`. Whatever comes later is a question. So only these five words are taken for ever, and a kind can't be called like one of them.
- **New questions, new fields and new kinds don't change the version.** Only a change in what is there already would, and the plan is that this never happens.
- **A new Flab goes on speaking every version,** so nothing changes for an old extension. A new extension gets `unknown` for its new questions from an old Flab, and can do without or say what is missing. If its file names a version that this Flab doesn't have, Flab doesn't start it.
- **Flab never leaves out what it doesn't know in a question.** It answers `unknown`, because leaving a field out could do something else than was asked. A question without a number, or with one that is still open, ends the extension. A line that it doesn't know is left out and counted.
- **Neither side writes a name twice** in a line: two readers could understand that differently.
- **A line of an extension has at most 1 MB.** That can grow and never shrinks. A line of Flab has at most 32 MB, and that never grows.

What protects:

- **A secret never reaches the code.** The first line has the names of the secrets that Flab adds to requests, never their values, and a setting that is a secret isn't among the settings. In an answer, Flab leaves out cookies and puts `•••` where a secret would be.
- **`run` starts only a program that the file names,** and a person has allowed it, because it can do whatever they can. The arguments are a list without a shell between, and that protects from nothing: a named program can run others, as `env` or `python3` do. Only the person's yes protects. Flab ends a program only through the handle that starting it gave, and what a program leaves running isn't ended.
- **`send` is empty, because the extension has nothing to say about it.** Flab makes the request, from `writes` in the file of the extension and from what the person saw and wrote. It works once: a second one is refused, also after one that failed, and so is every `send` in a run that only gives. Everything else in such a run only reads, whatever the file says, and no redirect is followed. Flab believes "done" only if the server said yes, and "refused" never if it can have happened.
- **A component of WebAssembly gets two functions, to say a line and to hear one, and nothing else.** Flab gives no WASI: no files, network, environment, clock or random numbers ([0075](0075-where-typescript-runs.md)). One that asks for more is refused, and Flab says what it asks for. That is also how a later version of the interface is told apart: it has to ask for something that this one doesn't have.

**Nothing changes for the connectors that only print lines.** They are extensions that never ask. A program or script that asks has `contract: 1` in its file, and only then Flab writes to its input. For TypeScript and WebAssembly, Flab's own process speaks the contract, with [three more lines](../extensions.md#between-flab-and-its-own-process) that aren't part of it, because both sides are always the same program.

**There is room for more without a new version,** and none of this is built: reading a file of a run for a checker (a question `read`, and `check` instead of `give` in the first line), changing something else, such as closing a ticket (another `what` in `change`), and news without being asked again (the file says that it stays, and Flab closes its input when nobody needs it any more). An extension only ever gets a first line of a sort that its file names.

### Two normal formats, and two exceptions

| | For | Files to deliver | What the user needs | Can reach |
| --- | --- | --- | --- | --- |
| **TypeScript,** run by Flab | Nearly all | One | Nothing | The servers that it names |
| **WebAssembly** (`.wasm`), from Rust, Go or another language | Much computing, or a library that only exists there | **One, for all systems** | Nothing | The servers that it names |
| Exception: **a program** for the system | What has to use the computer itself, such as a local database or a video encoder | One for each system | Nothing | Whatever you can |
| Exception: **a script** in Bash, Python or another language | What you have already | One | That language | Whatever you can |

The first two need no warning. The exceptions get the one question of [Trust](#trust). All four speak the same contract.

**TypeScript is the normal way,** for pages and for connectors: one language for everything, nothing to install, the same on every system, and agents write it well. A connector is one function that gets `settings` and `fetch` and yields tickets ([Make a connector](../connectors.md)). Where it runs, what a request may do and what needs a yes is in [0075](0075-where-typescript-runs.md). In short:

- **Flab runs it in a small JavaScript engine,** QuickJS-NG, in a process of its own with limits on time and memory. **The engine is no wall by itself:** it is written in C, and holes in it are to be expected. So its process has no network, no files and no token, and is locked before it sees the code.
- **It reaches only the servers that it names,** and no files, so it needs no warning. Flab checks each address, also after a redirect, and the address that a name stands for. A server that the author wrote into the file has to be `https` and on the internet. One that you write into the connection can be anywhere, also at home.
- **A token is added by Flab,** to requests for the one server that the file names for it. **A token that can write can be used to write,** also by code that never sees it. So a connector may only read (`GET`), unless its file says that it changes things, and then Flab asks you before it runs. A server that wants questions as `POST`, as GraphQL does, needs the second.
- **A command such as `gh` is possible** if the file names it under `runs`. Then it counts as something that runs programs.
- **It isn't Node, and not a browser.** It has [parts of both](../node-in-extensions.md), and what is missing is an error. There is no `Intl`: what depends on a language should be a mistake and not a wrong answer.

**WebAssembly is for compiled extensions:** components that Flab runs in Wasmtime, with the same contract. The runtime is part of Flab, whose size isn't a problem now. Loading it only when somebody needs it is a possible later improvement.

**Programs and scripts for the system stay the exception.** Flab marks them clearly as trusted, because they can do whatever you can. Today they are the commands of [0070](0070-providers-and-connections.md). A list such as `needs: [python3, jq]`, so that Flab says what is missing and how to install it before it starts, isn't built.

### The Rust library

A component reads and writes the lines itself. The example in Rust had about a hundred lines of that, and every author would write them again. TypeScript has `@forkline/flab-connector` inside Flab, but a Rust library has to get to the author's computer, and it isn't on crates.io.

- **`flab-connector` is a small crate in Flab's source,** with the words of `@forkline/flab-connector`. It has no async runtime and writes no `unsafe` itself: only the bindings that `wit-bindgen` generates do.
- **`flab new connector --language rust` writes a copy of it into the connector,** and `Cargo.toml` depends on that folder. `flab` carries the files, so they are those of the `flab` that made the folder. A connector keeps its copy, and an old copy keeps working, as the contract never breaks. The copy is part of the connector's folder, so a person who allows it sees the files.
- **It also writes the `main.wasm` that was built from them** (126 kB), so that the new connector passes `flab check` before anything is installed. It is checked in next to the template, and a test fails when what it is built from changes. **Flab itself builds nothing.**
- **A panic becomes the problem of the run,** with the file and line, because a component has no log. Reading a setting that isn't declared is a mistake, not an empty text, in both languages.

### What keeps Flab light

- **What you don't open costs nothing.** Flab reads a list of what is installed, and starts nothing. Reading what a hundred extensions are took under 0.1 s ([experiment 50](../experiments/0050-connectors-in-typescript.md#a-hundred-extensions-that-nobody-opens)).
- **One runs only while it's asked something,** in a process with limits on time and memory, and ends after it.
- **WebAssembly is compiled for each question,** which takes about a tenth of a second for a small connector ([experiment 53](../experiments/0053-components-in-wasmtime.md)). Keeping what was compiled can come later.
- **Nothing is changed outside Flab's data folder:** no `PATH`, no packages of the system. A run keeps the version that it started with.

### Flab's own connectors

GitHub and Forgejo are TypeScript connectors that come with Flab. They need no `jq` or `curl`, and are the examples that others copy. They were Bash before, and the idea of writing them in Rust is dropped. GitHub goes on using `gh` for its sign-in. Giving it a token instead isn't built.

### Adding

**One step to add, one step to share.**

- **From a Git address:** `flab add https://code.example/acme/tasks`, with `@v1.2.0` or `@` and a whole commit after it if you want that one. Also from a folder on this computer: `flab add ./tasks`.
- **"Add to Flab" on a web page,** `flab add acme/tasks` with the name alone, and the search in the Tools workspace need the list, and [wait for it](#what-waits-for-the-list).
- **It can bring others along,** such as a board with its connector. You see all of them in the same question. It brings only what is in its own repository: if it needs an extension from somewhere else, it says so in its README, and you add that too.

#### What gets onto your computer

**One commit, as plain files, and nothing of it runs.** Git gets that commit into a new repository in a temporary folder. There is no checkout: Flab reads the files out of it and writes them into its data folder. So no hook, filter, attribute or submodule of it means anything.

- **Only `https` and SSH,** with your own Git's sign-in for that host. Not `http`, `file` or `ext::`, and no address with a name or a password in it, because the address is written into your Flab repository.
- **A tag or a whole commit.** A short hash could mean another one tomorrow. The hash of a tag isn't one of a commit, and is refused.
- **Links and repositories inside of it stay out,** and the question names them. So do hidden files and `node_modules`.
- **A path that could mean something else refuses the whole extension:** with `..`, with characters that aren't plain, or that differs from another only in capital letters.
- **At most 2,000 files, 20 MB for one and 50 MB for all,** and 100 MB and two minutes for Git.
- **Flab reads and builds it as `flab check` does,** without running it. So the recorded answers of a connector aren't tried: that could start its program. With a mistake, it can't be added.

#### Names

**An added tool is called `acme/tasks.board`:** the last two parts of the address, and the folder of the tool. If the repository itself is the tool, it is `acme/tasks`. From a folder on this computer it is `folder/tasks`. Yours stay `local/board` and Flab's `flab/run-list`.

- **It never takes the place of Flab's or yours.** Yours can't have a `/` in their names, and if both add the same kind, yours counts.
- **Nobody can be called `flab`, `local` or `folder`,** or like something that looks like it, such as `1ab`.
- **Its name is behind each title that Flab shows,** such as “Runs · acme/tasks”, also for its actions, kinds and connectors.
- **Two addresses can end in the same name.** The one that you said yes to counts, and Flab doesn't add the second. If the address changes in the file, the question says so, and what the tools of the first one stored is removed after your yes.

#### What can be added

| Kind | |
| --- | --- |
| **Tools, panels and connectors** | Yes. Each names in its file what it can do, and Flab holds it to that. |
| **Factories and skills** | **No.** They are texts that lead an agent, and the agent works with your rights. What it does then depends on the text and on the model, and no question could say that honestly. `flab check` can't find it either. |
| **Workspaces** | Only through "Make it mine". They name tools by where they are, and stand among your own. |
| **Themes** | There are none yet. |
| **Products and connections** | Never. They are about your work, and connections can have your values. |

The question names what is in the repository and isn't added, with the reason. For a factory, get the repository and read it, as you would with a script.

#### What waits for the list

`flab add acme/tasks`, "Add to Flab", trusted authors, updates by themselves, and taking a version back. The list needs the final name and a public place. Until then, everything is from an address, with the last row of the table below.

### Trust

| | Who | When you add it | Updates |
| --- | --- | --- | --- |
| **Flab** | Comes from Flab | No question | By themselves |
| **Trusted** | An author that the list, or you, trust | No question | By themselves |
| **Community** | Everyone else on the list | **One** question for the whole extension: what it does, and whether it runs programs on your computer | By themselves. It asks again only if it newly runs programs, or wants to change something for you. |
| **From an address** | Not on a list | The same question, and that nobody checked it | When you press "Update", at once. It says what changed, with the way back, and asks first only if it can do something new. |

- **"Trust everything from acme"** is one tick in that question. A company sets it for its own list, and nobody there is asked.
- **A tool without commands runs in its isolated frame** ([0014](0014-isolated-tools.md)), without files or network. That stays, and nobody notices it.
- **The one yes counts for all its commands,** as with a tool of your own ([0016](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands)). There a script may change without a question, because you, your agent or your colleagues change it. Here a stranger does, so an update that can do more asks, and nothing updates by itself.
- **The yes is for exactly what you saw:** for the content of all its files, not for a name or a tag. Flab compares that again before it builds them and before each command and connector runs. What is new doesn't count until you say yes, and what you have goes on until then.
- **Nobody takes the place of an author's names.** If two extensions describe the same kind or action, yours counts, and then the one of the author whose name it begins with.
- **A connection asks on its own,** as for every connector: only then are there a token and values of yours ([0075](0075-where-typescript-runs.md)).
- **A commit that no branch or tag there has now is said.** Some hosts, such as GitHub, give out what a stranger put into a copy under the address of the original, so a line with such a commit would look as if it were from the author. It can also be only an older one, so it isn't refused.
- **What counts as new in an update,** for each tool and connector on its own: another command, program or variable, a kind that it reads, a server, and something that it changes or asks Flab to do. **A script that changed isn't new,** because it had your account before. It used to be, and then nearly every update of an extension with commands asked the whole question. Now the result says which commands start something else. What you risk: if the author of an extension that you use turns bad, or somebody takes their account, one press on "Update" starts their new script with your account. The question didn't stop that either, unless you read the script. Two things still ask: a version whose tag was moved or doesn't exist, and an update that you start in a terminal, because an agent can start it there too.
- **Only a person says yes,** on Flab's page or by typing it in a terminal. A tool and a run can't, and a script has nobody who answers. A program with your account can pretend to be you there, as it can anywhere on your computer.
- **Deleting something and opening links still ask** ([0014](0014-isolated-tools.md)).

### What the list does

The list is a Git repository and a web page made from it. There is no server of our own to run. Anyone can have a list of their own, such as a company, and Flab can use several.

1. **An account proves the name:** `acme/…` belongs to the account `acme` on the Git host. Names that look like known ones are refused. A name is never given to somebody else, also when it's abandoned.
2. **A program checks each version:** `flab check`, secrets, known malware, and what is new in what it may do. If all is well, it goes in without waiting for a person. Anyone publishes, some recommend, you decide.
3. **A new version waits a day** before others get it by themselves. Whoever wants it now presses "Update".
4. **A bad version is taken back,** and Flab turns it off on every computer that has it.
5. **"Trusted" is given by a person,** to an author and not to a version. The checks still apply.

### Sharing

- **"Share" next to every tool, connector, factory and whole workspace.** Flab runs the checks, takes the pictures, writes a first description, shows what will be public, and opens the pull request for you.
- **Built as `flab share` and `POST /api/share`, for tools, connectors and workspaces.** Flab makes a folder with a new Git repository of one commit and **sends nothing anywhere**: it says what to type to push it. No pictures, no pull request and no list yet.
- **On Flab's page,** "Share" is next to what is yours, and never next to what came with Flab or from others. What belongs together is ticked and can be left out. The places come before the files, each is ticked as looked at by the person before the folder can be made, and what looks private in it is hidden until they press. That guards against pressing on without reading, and is no protection: `flab share` and `/api/share` take the yes without it.
- **Factories and skills can't be shared from here yet.** Flab [can't add them](#what-can-be-added) by a question, and what came out couldn't be added. Their files are yours to give away.
- **What goes in** are the files that adding would take from the chosen folders: no links, hidden files, `node_modules`, repositories inside, or anything that Git ignores, and Flab names what stays out. A tool or connector that is a repository of its own is refused, because Git doesn't say here what that one ignores. It passes `flab check` and is built, or nothing is written. A connector's recorded answers aren't tried, and are in the files and in the search.
- **The commit is by whoever Git says, and you see that first,** because the e-mail address becomes public, and you can choose another for this commit. Git gets no setting of your computer for it: no signature, and the time without your zone.
- **The licence is your choice,** and Flab suggests none. The README is written from the titles and from what each part can reach, and says where a copy came from.
- **"Share" starts from an empty folder** with only what you chose. A clean difference can still have private values [in its history](../research/earlier-design.md#private-values-in-a-clean-diff), so your Flab repository and its history are never what is sent.
- **Before anything is shared, Flab searches it** for tokens and keys of known forms, private keys, addresses with a password, values given to names such as `password`, names of files such as `.env`, paths of a home folder, the values of your connections and of your settings of panels, the hosts of your connections, of your Flab repository and of what you copied from, and your name and address in Git. A token of yours is also found over several lines and in base64. It says the file, the line and what kind of thing is there, and **never the thing**: not in a message, not in a log. Your values are only compared in memory. A value under 6 characters or a common word isn't searched for, a file over 2 MB or one that isn't text is named for you to look at, and **it can't find everything**, which it says.
- **A whole setup is one link:** the tools, how they are arranged, and which connections it needs. Never your settings or tokens. You can take one part of it, and don't have to take all.
- **"Make it mine"** copies an extension with its workspaces into your Flab repository, and you change it or ask an agent to. It overwrites nothing. A comment in each `extension.yaml` and the commit name where it came from, and so does sharing it again. For a folder of this computer that is only its name, because others may read your Flab repository. From then on its commands ask as yours do.
- **A page for each one,** with pictures and an "Add to Flab" button for a README. Because a tool is a web page, it could also run there with example data, before you install anything. We haven't tried that.

**In your Flab repository** there is one line for each extension in `extensions.yaml`: its address, its commit, and the tag if there was one. With the list, `- acme/tasks 1.2.0` comes too.

```yaml
- https://code.example/acme/tasks 4f2c9d0e8b7a61524334f5e6d7c8b9a0f1e2d3c4 v1.2.0
```

- **You see the commit first,** as with every change from Flab. Without the line, nothing of the extension is loaded, and without your yes neither.
- **The files are in Flab's data folder.** After a `git pull`, a colleague gets one question for all that is new. Flab fetches it only when they ask for it.
- **A folder of this computer** means nothing to a colleague, so its line is in the data folder. Flab takes a copy, and "Update" takes another.
- **"Remove"** takes the line out, your yes, and what its tools stored for themselves. A colleague stops loading it with their next `git pull`.

### Kinds

**A kind only grows.** Others may use `acme/note`, so a new version can add fields that may be missing. It can't remove one, or change what one means. For that there is a new name. The list checks it.

**A kind can be shared without a tool.** If two extensions of different authors use `acme/note`, neither should need the other. So a package can contain only a kind: its fields, what they mean, and examples. The list keeps it, also when its author is gone.

### What is downloaded

This part is **proposed**.

**One file, `tasks-1.2.0.flab`:** an ordinary `.tar.gz` with the folder in it, which has `flab.yaml` (name, version, licence, what it needs), a README with pictures, and a folder for each connector and tool.

- **The source is always in it,** also next to a `.wasm`. "Make it mine" needs it, for you and for an agent.
- **Only a program for the system has one file for each:** `tasks-1.2.0-linux-x64.flab`, `-linux-arm64`, `-macos-arm64`, and you get yours. Inside is an ordinary executable, `bin/tasks`, and `run: [bin/tasks, …]` finds it. For Linux it is linked with everything it needs, so that it doesn't depend on the distribution. If there is none for your system, Flab says so before you add it.

### The way from the author to you

This part is **proposed**.

1. **The author sets a Git tag,** or presses "Share", which does it for them. For TypeScript and scripts that is all, because nothing has to be built.
2. **For WebAssembly, one build is enough,** on the author's computer or in CI: `flab new connector --language rust` makes a project in which it works. Only a program for the system needs a build for each, and the project has the CI for that too.
3. **The list packs, checks and keeps the files,** with a digest, as releases of its own repository. So an extension doesn't disappear with its author's repository. That is why the list takes only open licences.
4. **Flab downloads the file,** compares it with the digest in the list, and unpacks it in its data folder. **No script runs while installing.** The version before stays, so going back is one click.

**From a Git address without a list,** Flab gets [the commit itself](#what-gets-onto-your-computer). A compiled program would come from the release of that tag, which isn't built: until then it has to be in the repository. **In a company without the internet,** `flab add ./tasks-1.2.0.flab` works with a file.

## Order

1. **`flab add` and updates,** first from an address, then from a list with "Add to Flab".
2. **"Share" and "Make it mine",** with the list and its checks.
3. **A whole setup as one link, and trying a tool on its web page.** These come [later](../plan.md#later).

1 and 2 come before the first release: a release without them has nothing to pass on. The list needs a public repository, so its first real use waits for the release.

## Alternatives

| Option | Why not |
| --- | --- |
| **The language and the format** | |
| QuickJS inside of WebAssembly, so that there is one sandbox | 500 tickets take twice as long, it only knows UTC, its errors are worse, and every TypeScript extension would need Wasmtime ([experiment 50](../experiments/0050-connectors-in-typescript.md#what-is-different-in-c)) |
| V8 or Deno inside Flab | Much better support for npm packages, but more memory and a sandbox that is harder to build. It wasn't measured. |
| Python, Lua or Starlark as the language | Pages are TypeScript already. Python has to be installed or brought along, and Lua and Starlark have few packages. A script can still use Python. |
| MCP as the whole interface | It is made for models: names and answers differ between servers, most give text, and none knows Flab's kinds |
| Only programs for the system | Every author needs builds for several systems, and each one can do whatever you can |
| Only WebAssembly | A panel is a web page anyway. For ten lines of code, a build is a step too many, and nobody can read the result. |
| No code, only a YAML file that says which field goes where | The earlier design wanted that. Panels have it. For connectors it soon needs conditions and pages, and is a poor language then. An agent writes the ten lines of TypeScript. |
| Require Node, Deno or Python | One more thing to install, in the right version |
| npm packages in an extension | Flab would need a package manager. Whoever wants one bundles it into `dist/` or `main.js`. |
| Container images | Need Docker, and are slow to start for something that runs every minute |
| **The contract** | |
| JSON-RPC, as in the earlier design and in MCP | A line of `jq` couldn't speak it any more. It adds names, codes for errors and a greeting, and the things that count here would still have to be defined. |
| An interface for each language | The TypeScript one would be the real one, and the others copies that lag behind |
| A typed interface for WebAssembly, with a record for a request and one for a ticket | It looks nicer. But a record can't get a new field without becoming another interface, and then every compiled extension would have to be built again. With lines, Flab has one loop for all, and the same tests. |
| Lengths and bytes instead of lines | Faster for large answers. But nobody could try an extension in a terminal, or write one in Bash. |
| A type for each line, `{"type": "ticket", …}` | The connectors that exist would break, for nothing |
| Agree on a version first, with a greeting from both sides | A script would have to read before it prints. The file says it, and Flab knows before it starts anything. |
| Only `base64` for what is sent and received | Everything would be a third longer and unreadable, for the few answers that aren't text |
| A line at the end that says "done" | The exit code says it, also when a program crashes |
| **The Rust library** | |
| A Git dependency with a tag | Needs a tag for each version of Flab, the network and a public address that stays. A tag can be moved. |
| Publish on crates.io | Not published yet, and a name there is taken for good. This can come later, and then `flab new` writes a version number. |
| No `main.wasm`, so that `flab new` needs a build | The new connector would fail `flab check` until the author has two tools |
| Build it in `flab new` or `flab check` | Flab would start a compiler, which runs code of others while it builds |
| Macros that derive the ticket from a struct of the author | More to learn and to depend on than a `Ticket` with its fields |
| **Adding and sharing** | |
| `git clone`, with everything dangerous turned off | Git can start programs in a dozen ways, and there will be another one. Reading the files of one commit has none. |
| The name without the author, as long as it's free | Then a new tool of yours, or the next Flab, would change what a name means |
| Added factories, with the question for the engine and its commands | The question would show the harmless half. What the agent is told to do is the other one. |
| A yes for an author or a tag | A tag can be moved, and an account can be stolen |
| Copies in your repository, and a question for each command | The first version of this proposal. Too many steps for something you only want to try. |
| A person reviews everything first, as Raycast does | Authors wait, and somebody has to do it every day |
| No question at all | One yes costs a second, and it is the only moment to say that there is no sandbox |
| npm as the place | An account and a tool that Flab doesn't need otherwise, and scripts that run while installing |
| A server with accounts and payments | Someone has to run it. A page made from Git is enough to begin. |
| The list builds compiled programs | It would run code of strangers, and pay for it |

## Consequences

- **After your yes, an extension that runs programs can do whatever you can.** The checks find what is known, and not everything. A stolen account of a trusted author reaches many people. The day of waiting and taking versions back limit that, and don't prevent it.
- **The contract and the interface for WebAssembly can't break** once extensions are compiled against them.
- Flab gets a JavaScript engine, a library for HTTP and TLS, and a runtime for WebAssembly, which all have to be kept up to date. In [experiment 50](../experiments/0050-connectors-in-typescript.md#what-lab-grows-by) Flab grew by 18.8 MB, and a clean build took about a minute longer.
- The small engine isn't Node: packages that need files, processes or sockets don't work in it. Some of Node's modules are there.
- One loop on Flab's side serves every language, with one set of tests. An extension can be tried by hand: write a line, read a line. Authors get types, and `flab check` runs a connector against recorded answers.
- A binary answer is a third longer on its way. For what connectors read, that is rare.
- A component gets no clock and no random numbers, unlike TypeScript.
- The Rust library has no `each` and no `unknown`: a `None` says that something isn't known. A newer Flab doesn't change a connector's copy: to get a newer one, copy `flab-connector/` from a new connector.
- Several ways to run something have to be kept working. The first is the one in all examples.
- Somebody has to look after the list: give trust, take versions back, answer reports.
- If the host of the list is down, what you have goes on working. A new computer can't get what isn't there any more.

## Still open

- **Whether checkers, actions and automations use the same contract.** It has to leave room for that, for example for reading the files of a run.
- **macOS and other systems without a lock.** The lock of the engine's process exists only for Linux, and only for x86-64 in the prototype. Also open is what macOS demands of downloaded programs. Flab is for Linux first.
- Whether Flab adds `DOMParser`, `XMLHttpRequest` and `zlib`, which few packages need ([experiment 52](../experiments/0052-parts-of-node-in-the-engine.md)).
- Whether an existing MCP server can be used as a connector. There are many, but none knows Flab's kinds.
- What happens when a kind changes ([0070](0070-providers-and-connections.md#still-open)).
- Whether the list shows how often something was added. It helps to choose. Flab sends nothing about you, so only downloads could be counted.
- What an author has to do to be trusted. At first the maintainer of Flab decides, later a few maintainers.

## See also

[The lines of the contract](../extensions.md#the-lines-of-the-contract) · [Make a connector](../connectors.md) · [How others share extensions](../research/sharing-extensions.md) · [0015](0015-three-ways-to-make-a-tool.md) for your own copy of a tool · Experiments [50](../experiments/0050-connectors-in-typescript.md), [51](../experiments/0051-npm-packages-in-extensions.md), [52](../experiments/0052-parts-of-node-in-the-engine.md) and [53](../experiments/0053-components-in-wasmtime.md)
