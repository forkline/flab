# Wave 5: living in it

## Step 19. Recovery screen

**Result:** a broken tool never keeps you from your work.

- Served by the core as plain HTML at a fixed address. It uses no tool, theme file or extension.
- Shows running and waiting runs, open questions with their answers, and evidence as plain files.
- Turns an extension or a workspace off, and shows the last change to it.
- `flab serve --safe` starts with only Flab's own tools.
- Flab's page offers it when a tool fails again and again, or the page can't start.

**Tests:** an extension with a broken file, a workspace that names tools that don't exist, a theme that can't be read, a shell that fails to load.

**Built**, as [0105](../decisions/0105-the-recovery-screen.md) says. The screen is at `/recovery`, in `crates/flab-core/src/http/recovery*`. What it doesn't offer, it says where to do: allowing for a whole conversation, filling in a form, a yes to a tool's command or a connection, and agents that run elsewhere. It was tried through the program and in Chromium, not in another browser and not with a screen reader.

**Built after it:** the page [sends nothing before Flab proved that it is there](../decisions/0027-signing-in-a-page.md#before-the-page-sends-anything), and never its key. Loading the page again while another program has Flab's port isn't covered.

## Step 20. First start

**Result:** from nothing to a finished run by following the screen.

How it guides without a tour, and which parts can come earlier, is in [0102](../decisions/0102-first-start-without-a-tour.md), from [this research](../research/first-start.md).

1. Install one file.
2. `flab` creates the Flab repository, or uses one you have. For one of your team, a list says what it still needs from you: connections to complete, where its products are, and engines that aren't here ([0101](../decisions/0101-shared-and-yours.md)). About 300 lines.
3. Add a product by choosing a folder. Flab suggests its checks from what it finds, such as a `justfile`, and you confirm.
4. Add an engine. Flab finds installed ones, tests that they answer, and says what they may do on your computer. See [0007](../decisions/0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab).
5. Start a small task with a factory that comes with Flab.

- Upgrading replaces one file. Flab copies its database before changing it, and refuses to open one from a newer version.
- An uninstall note says where everything is stored.

**Built: parts 2 to 5, and the two lines after them.** Empty places say what belongs there, "Look at this repository with me" begins a guided first conversation ([experiment 66](../experiments/0066-the-first-conversation.md)), and "Get ready" and "First steps" on Today are as [0102](../decisions/0102-first-start-without-a-tour.md#settled-while-building) says. Flab copies its database before an upgrade, and [the note on upgrading and removing](../uninstall.md) says where everything is.

**Part 1, installing one file, waits for the final name.** It needs: the name, as it is in the program, the data folder and the Git branches; where releases are published and how they are signed; a release build for each system and processor, with the page and the tools inside (`just build` makes one for the computer that builds); a way to say that a newer one is out, or a decision that there is none; and, for packages, a maintainer's choice of which ones.

**Open:** Git was only taken away by its settings, and no engine by an empty `PATH`, in temporary home folders, and the full disk by a limit on the size of a file for Flab's own process. None of this ran in a clean container. The prompt of the first conversation was measured, the starter factory with a real model wasn't.

**Tests:** in a clean container, with no Git identity, no engine, a folder without Git and a full disk.

**Done when:** someone who hasn't seen Flab gets a finished run without help, and we watched where they hesitated.

## Step 25. Extensions in TypeScript and WebAssembly

**Result:** a connector needs nothing installed, and reaches only what it names. See [0072](../decisions/0072-what-an-extension-is-made-of.md) and [experiment 50](../experiments/0050-connectors-in-typescript.md). It comes before step 24, which needs it.

| Part, in this order | What | Done when |
| --- | --- | --- |
| 1. The contract and the TypeScript process | Versioned messages, described in [0072](../decisions/0072-what-an-extension-is-made-of.md#the-contract). QuickJS in a locked process without network, files or token. Flab's side makes the requests, checks the servers and adds the token. A connector with a token only reads, unless its file says that it changes things. | A connector gives tickets through Flab, and tries to reach another server, a file or the token fail |
| 2. TypeScript for authors | `@forkline/flab-connector` in the builder, types, `flab check` against recorded answers, and Flab's GitHub and Forgejo connectors in TypeScript | Both give the same tickets as the Bash ones, without `jq` or `curl` |
| 3. WebAssembly | Components in Wasmtime, with the same contract | The same example in Rust gives the same tickets, with the same checks and limits |
| 4. For other authors | A Rust library, `flab new connector` and the guide | Someone who only has the guide makes a connector that works, in TypeScript and in Rust |

**Built: parts 1 to 4.** `crates/flab-extension` is the contract and the locked process. `@forkline/flab-connector` is in `flab-build`, its types in `connector.d.ts`, and GitHub and Forgejo in [`connectors`](../../connectors) are TypeScript. `flab check` runs a connector against its `recorded.json`. What needs a yes is in [0075](../decisions/0075-where-typescript-runs.md#what-needs-a-yes).

`flab new connector` makes a folder that passes `flab check`, in TypeScript or Rust, `flab-connector` is the Rust library ([0072](../decisions/0072-what-an-extension-is-made-of.md#the-rust-library)), and [the guide](../connectors.md) says it in the order of the work. It was tried with readers who had only the guide and a built `flab`: they made connectors that work, in TypeScript and in Rust, and what stopped them is fixed. Step 25 is complete.

A `.wasm` runs in Wasmtime, locked in two steps ([0075](../decisions/0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache)). The Tasks connector in [Rust](../../crates/flab/tests/tasks/rust) gives what the one in TypeScript gives. Measured in [experiment 53](../experiments/0053-components-in-wasmtime.md).

## Step 24. Sharing

**Result:** you add an extension that somebody else wrote after one honest question, and give yours away without sending anything private. See [0072](../decisions/0072-what-an-extension-is-made-of.md#adding).

**Built: the core and the command line.** `flab add` with an address or a folder, `flab add` alone for what a colleague added, and `flab extensions` to list, update, remove and copy ([Extending Flab](../extensions.md#sharing)). Getting the files is in `crates/flab-runner/src/git/strange.rs`, names and lines in `crates/flab-factory/src/added.rs`, and the question, the yes and the changes in `crates/flab-core/src/tools/added`. Tried only with repositories on the same computer in the place of a server: not with a real Git host, and not on macOS.

**Built: parts 1 to 4, Flab's page.** An added tool works and is shown as somebody else's, the question is in `ui/shell/src/AddedQuestion.svelte`, the page is "Tools", "From others", and Today and Tools say what waits for a yes. Tested in `ui/tests/core/adding.spec.ts`, with Chromium only. Its commands run by the one yes, so the page has no question for one, and a panel that a workspace's file opens still waits for "Open it", as for every tool with commands.

**Built: the search for private values (part 5),** in `crates/flab-core/src/private.rs`, with the forms of tokens in `crates/flab-factory/src/secret.rs`, which also warn when a workspace is saved. Over Flab's own tools, connectors, templates and examples it finds no secret and no value, and names one built file that it can't look into.

**Built: the core and the command line of "Share" (part 6),** in `crates/flab-core/src/tools/share.rs`: `flab share` and `/api/share` ([Extending Flab](../extensions.md#giving-yours-away)). Not for factories and skills. Tried with temporary repositories only, and nothing was pushed to a real host. What a Share leaves that ends in the middle is removed by the next one, in `tools/share/scratch.rs`; its tests leave such folders behind without ending any process.

**Built: "Share" on the page (part 7),** in `ui/shell/src/SharePage.svelte`, tested in `ui/tests/core/share.spec.ts`, with Chromium only. A line with several findings is one place on the page, with one tick, and the answer still lists each finding. For it, `GET /api/share` also says what belongs together (`goes_with`), and each place says which part of its line to hide (`hide`). A file that is too long to show, or isn't text, is only named, and the person opens it in their repository.

**Reviewed as somebody who wants to do harm.** Fixed, each with a test: a commit from a stranger's copy that looked like the author's, a command that was changed after it was built, an update that hid what one part can newly do because another part could already, names taken from another author, characters that control a terminal, and forms of tokens that the search missed. Not covered: the built page of a tool isn't compared again before it is shown.

**What a page gets for "Share":** `GET /api/share` answers with `can` (`what`, `kind`, `title`, `goes_with`), the `author` that Git has, and `not_yet`. `POST /api/share` with `{"what": ["tools/board"], "to": …, "licence": {"name": …, "text": …}, "author": {"name": …, "email": …}}`, all but `what` optional, writes nothing and answers with `asks`, `broken` or `done`. An `asks` has `question` with `files`, `places`, `search`, `author`, `to`, `left_out`, `says` and `again`, which is the body to send for a yes. The types are in that file.

**What a page gets:** `GET /api/added` is the list. `POST /api/added` with `{"do": "add", "what": …}`, `new`, `update`, `remove` or `mine` changes nothing and answers with `asks`, `broken`, `same` or `done`. An `asks` has the whole question, and `question.again` is the body to send for a yes. The types are in `crates/flab-core/src/tools/added`.

| Part, in this order | What | Size | Tests |
| --- | --- | --- | --- |
| 1. Added tools on the page | Calls for commands use the whole name (`/api/tools/acme%2Ftasks.board/…`) and not `nameIn`. `folderOf`, `placesIn`, the link to the recovery screen (`kind=extension` and `acme/tasks`) and the dev server know `from: 'added'`. "Change", "History" and "Ask an agent" aren't offered for one. The rights of its commands don't say "after you allow it". A command that isn't allowed can only mean that the extension waits for a yes, so the page leads to part 3 | S, 200 lines | An added tool runs a command, a mistake in it names its file, a question of it says `acme/tasks` and never `tools/…`, its recovery link turns off the right one |
| 2. The question | One component for `question`: each extension with its address, commit and tag, each part with what it reads, changes, reaches and runs, `says`, `not_added` and `left_out`, then the plan with its diff and commit. For an update `asks_again` comes first, then the diff. All text of the extension goes through `visibly` and is never a link or HTML. "Add" isn't focused and comes after everything. If the answer is `asks` again, it says that something changed. `EditPlan.svelte` already shows a plan | M, 350 lines | Text with hidden characters and with HTML, 40 parts, a long diff, 320 px, keyboard alone, both themes, a second Flab that changed the file in between |
| 3. The page for adding | In Tools: a field for an address or folder with "Look at it", the list with its state, and "Update", "Remove" and "Make it mine". It says that Flab is getting it, because that can take two minutes, and a second press does nothing. `broken` is shown with file and line. With `--safe` it says why nothing is there | M, 350 lines | Add, update with and without something new, remove one that a workspace and a connection use, a copy that finds a file, an address with a password (it isn't shown again), leaving while it's being fetched |
| 4. What a colleague sees | One line on Today and in Tools when `state` is `new` or `changed`: “2 extensions wait for your yes”, which opens the question of `new`. A workspace with a tool that isn't there yet says so in the panel, with the same button. Nothing is fetched before the press. No sound, no badge that stays after "Not now" | S, 200 lines | A `git pull` with two new ones and one that can't be reached, "Not now", a line that was changed to another address, a workspace that names one |
| 5. The search for private values | In the core, a function that takes a folder and gives places: file, line and why. Known forms of tokens and keys, names of files such as `.env`, values of the person's own connections and settings (compared in memory, never written into a message), home folders, names of hosts from connections, and the name and address of Git. It says that it can't find everything | M, 400 lines | One file for each form, a value of a connection, a secret in a recorded answer, a picture, a file that isn't text, no value in the answer or in a log, few false alarms on Flab's own tools |
| 6. "Share", the core | From an empty folder: copies only the chosen folders with the files that `flab check` knows, runs `flab check` and part 5, writes `README.md` from titles and rights, and keeps the origin of a copy. The person chooses a licence, and Flab suggests none. The result is a new Git repository with one commit and no history of theirs, whose author the person sees first. **Flab sends nothing anywhere:** it gives the folder and the commands to push it. `flab share <name>…` does the same | M, 400 lines | A value that was removed in an earlier commit isn't in it, links, ignored files, a tool that needs a kind of another one, twice into the same folder, what comes out can be added with `flab add ./folder` |
| 7. "Share" on the page | Next to your own tools and connectors: choose what goes together, every file that will be public with its text, the places from part 5, each of which has to be looked at, then "Make the folder" | M, 300 lines | With and without places found, a change of a file while the page is open, keyboard, 320 px |
| 8. Docs and a try | "Sharing" in Extending Flab with pictures of the question, and a try by somebody who only has the guide, with a repository on a real Git host, on Linux and macOS | S | The person says in their own words what an extension with a command can do |

1 to 4 belong together and are useful without the rest. 5 comes before 6, because nothing should be made to share without it. The list, "Add to Flab" and updates by themselves [wait for the name](../decisions/0072-what-an-extension-is-made-of.md#what-waits-for-the-list).

## Step 21. A week in Flab

**Result:** the proof that V1 works.

- Five working days building Flab in Flab. Another tool only when Flab can't do something, and each time gets one line: what, why and how long it took.
- At the end of each day, fix the one thing that cost the most.
- Measure: time to open, time until a conversation can be used, memory after a day, runs accepted at the first try, and how often we left.

**Done when** the list in [the plan](../plan.md#v1) is true.

Afterwards, write what we learned into an experiment record, turn rescued runs into cases, and review the order of V2.
