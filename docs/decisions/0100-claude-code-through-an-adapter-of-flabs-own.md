# 0100. Claude Code joins through an ACP adapter of Flab's own, over the installed `claude`

**Proposed** on 25 December 2026. That Claude Code is an engine in V1 is decided. This is how.

## Context

Claude Code was planned for V2 ([0007](0007-acp-for-engines.md), [0001](0001-flab-runs-factories.md#the-order-of-versions)). It is needed in V1. It doesn't speak ACP itself. Both ways to reach it work ([experiment 64](../experiments/0064-can-claude-code-be-an-engine.md)).

Who may sign in how, as Anthropic's [legal page](https://code.claude.com/docs/en/legal-and-compliance) said on 25 December 2026:

- About the SDK: "Developers building products or services that interact with Claude's capabilities, including those using the Agent SDK, should use API key authentication", and "Anthropic does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users."
- About Claude Code itself: "Nor does it prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription, including where a platform hosts Claude Code".
- About products that run it: "preinstalling or running Claude Code in your products or services [...] requires agreeing to our Commercial Terms of Service", and the binary stays unmodified, with all its ways to sign in.

The [help page about the SDK](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) says that the use of third-party apps still draws from the limits of a subscription. That is about what it counts against, and not a permission.

So: the installed `claude` with the person's own sign-in is the clearer way. Whether an open-source program on the person's own computer may use that sign-in through the SDK or the adapter **is unclear**, and reads as no. Whether Flab, which only starts a `claude` that the person installed, is a product "running Claude Code" in the sense of the third sentence is **unclear** too.

## Decision

**Flab has an ACP adapter of its own:** a crate that speaks ACP on one side and `claude -p` with stream-json on the other, started as `flab claude-acp`. To the runner it is an engine like any other, so the record, the screen and the map stay as they are ([0007](0007-acp-for-engines.md)).

- It runs the `claude` that the person installed, unchanged, and never touches its sign-in.
- It offers the person's own settings, skills, hooks and MCP servers, as in their terminal ([0081](0081-every-way-of-working.md)).
- **It never sends a remembered permission back.** It offers "Allow once" and "Reject". "In this conversation" is Flab's ([0055](0055-where-a-conversation-works.md#three-answers-to-a-request)). So nothing is written into a project's settings, and the mode doesn't change by itself.
- It gives `flab mcp` to `claude` over stdin, never as an argument, waits until it is connected, has it loaded at once, and allows its operations that only read. Two more change something, and it allows them [while a person's yes is there](#what-changes-something-in-flab).
- It says that it takes pictures, and passes those of a message on as image blocks after the words ([0061](0061-a-conversation.md#pictures-in-a-message)).
- It says which mode and model are really used.
- In its answer that opens a session it says which Claude Code this is and the versions that it was tried with, for [the description of the harness](0007-acp-for-engines.md#a-harness-describes-itself).
- Its tests use a scripted program that speaks like `claude`. Only [the tests that hold every harness to its description](0007-acp-for-engines.md#every-promise-and-denial-is-tested) use the real one, with a scripted model and without an account.

The parts that it needs are [step 27](../plans/wave-4-the-working-day.md#step-27-claude-code).

## What differs for a person, and what Flab says

| | OpenCode | Claude Code | What Flab says |
| --- | --- | --- | --- |
| Writing in the folder | Doesn't ask | Asks, unless the mode or your rules allow it | The mode, next to the field |
| Writing outside | Its shell doesn't ask | Asks, except in `bypassPermissions` | That a copy isn't protection, as before |
| Mode at the start, except in a conversation that you begin on Flab's page, which has [the one that you chose last, or full access](#full-access-in-a-conversation-that-you-begin) | Its own: it changes files and runs commands without asking, and asks for a few things, such as reading `.env` | The default in your settings | The mode, next to the field |
| "Reject" | Ends the turn | The agent goes on | For each engine what it does |
| A message that you add while it works | Gets it between two steps. Nobody hears when. | The same, and says when the model reads it. One that comes while it writes its answer gets the next answer. | In the message, [what became of it](0061-a-conversation.md#a-message-for-the-turn-that-works) |
| The same after "Stop" | Keeps it, and the model gets it with your next message | Gives it back, if the model hadn't got it | The same |
| "Stop" | May end the engine | Also stops subagents in the background | Nothing |
| Model | What you chose | Plan mode can use a larger one | The model of each answer |
| Cost | From the provider's price | A list price, also with a subscription | "at list price", never "you paid" |
| Folder trust | No such thing | Not asked: hooks and MCP servers of a repository run ([below](#what-starts-without-a-question)) | Which ones, by name and command, where you begin a conversation or a run |
| Old conversations | Kept | Its files go after 30 days by default | That it can't be continued, and the text stays |
| A stage of a run | Runs commands and writes. After a refused request it is told to go on without it. | Your own mode if it is `auto` or `bypassPermissions`, otherwise `acceptEdits`: then commands that need a yes are refused | In [factories](../factories.md#workers), and in the run |

## Alternatives

| Option | Why not |
| --- | --- |
| The adapter `claude-agent-acp` | It works with Flab today, but it is built on the SDK, for which the sentences above ask for an API key. It needs Node and about 100 packages, releases very often, and read the person's default mode when told not to. **A person with an API key can still name it as an engine,** and Flab should work with it. |
| The runner speaks stream-json itself | A second protocol in the runner, the record and the screen |
| OpenCode with an Anthropic model | Works already with a key, but it isn't Claude Code: not its tools, subagents, skills or rules |
| The interactive program in a terminal | Nothing to read but drawn text |
| Ask the person to wait for V2 | They decided |

## Consequences

- The messages for permissions, stop and modes are Claude Code's own. The documentation describes what comes out, and only parts of what goes in. A new version can break the adapter, so it names the versions that it was tried with, and says so when another one fails.
- Features that the adapter gets for free, such as forks, have to be built.
- Flab stays one file to install.

## What building it settled

From [part 1 of step 27](../plans/wave-4-the-working-day.md#step-27-claude-code):

- **One process of the adapter has one session and one `claude`.** When `claude` ends, the adapter says why and ends too, and the next message starts both again with the same session. Its answer to a turn then has a code of its own, so that the runner sends nothing more to it, also while it hasn't seen the connection close: a message that waits is held ([experiment 109](../experiments/0109-the-message-sent-into-an-ended-engine.md)). It ends only `claude` itself, through the handle: it closes the input, sends `SIGTERM` after 1 s and kills it 1.5 s later, inside the 3 s that the runner gives the adapter. A turn that still runs, as after a cancel or a time limit, is interrupted first. What `claude` itself started gets no signal from Flab.
- **`claude` gets the adapter's environment,** without what a Claude Code session sets for the programs that it starts: `AI_AGENT`, `CLAUDECODE`, `CLAUDE_EFFORT`, `CLAUDE_PID`, and `CLAUDE_CODE_` with `BRIDGE_SESSION_ID`, `CHILD_NOTES_DIR`, `CHILD_SESSION`, `ENTRYPOINT`, `EXECPATH`, `MESSAGING_SOCKET`, `MESSAGING_TOKEN`, `SESSION_ATTENDED` and `SESSION_ID`. `CLAUDE_CONFIG_DIR` and the variables for signing in stay.
- **It sets one variable, `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=1`.** Claude Code's shell would otherwise keep a `cd` for the next command. Then the same command could mean another folder, and "Allow in this conversation" compares the command ([0055](0055-where-a-conversation-works.md#three-answers-to-a-request)). With the real program, a `cd sub` didn't last to the next command ([experiment 69](../experiments/0069-who-can-start-something-in-claude-code.md)).
- **In a conversation it gets a list of tasks,** unless you [switched that off in Flab's settings](0007-acp-for-engines.md#a-harness-describes-itself) (since 1 January 2027): the runner starts the adapter with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` and `CLAUDE_CODE_ENABLE_TASKS=0`, and `claude` gets them from it. One that your environment sets stays as it is, and the `env` of your Claude Code settings counts over both. The second chooses `TodoWrite`, which sends the whole list each time, over the tools that change one task at a time ([research](../research/acp.md#claude-code)):
  - **Each `plan` of the adapter stands alone,** so the list is right after every restart. With one task at a time the adapter would have to put it together from single changes and ids, and keep it from one of its processes to the next.
  - **All models send the same.** Some have the tools for single tasks without any variable.
  - The documentation calls `TodoWrite` legacy. If it goes, there is no list any more, and nothing else breaks.
- **The adapter sends the list when that call succeeded,** as `plan`, and every entry with the priority `medium`, which ACP asks for and Claude Code doesn't have.
- **The cost so far is kept in the folder of the run or conversation** (`FLAB_RUN_DIR`), in `claude-<session>.json`. Claude Code 2.1.358 takes it along when it resumes a session, against what [experiment 64](../experiments/0064-can-claude-code-be-an-engine.md) said. The adapter sees which of the two happened.
- **What it can't read is skipped and counted** in the engine's log. A line that is longer than 16 MiB ends the turn only if it was the turn's result.

- **A message can go into the turn that works,** since 2 January 2027, with the adapter's own method `_flab/steer` ([0061](0061-a-conversation.md#a-message-for-the-turn-that-works)). The adapter gives it a `uuid`, so Claude Code tells what becomes of it ([experiment 97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md#a-message-in-a-running-turn)), and passes that on as `flab/steered`. One that becomes the next turn has a `result` of its own, and the adapter answers the runner's prompt only after both. "Stop" interrupts with `cancel_queued`, or such a message would still run. It takes none for a command, after "Stop", or from a Claude Code that never said that it works, because then nobody would know when it is done. Those wait for the end of the turn.

From part 2:

- **What the runner compares for "Allow in this conversation"** is the tool's name, the kind, the paths and the input, in every character, unless [the yes was for more](0055-where-a-conversation-works.md#what-allow-here-is-for). For a command the description doesn't count, for `Write` and `Edit` the texts don't. The title, which can be cut, doesn't count at all. The path that Claude Code says it asks about (`blocked_path`) is one of the paths. It is where a link leads, not the path as written ([experiment 69](../experiments/0069-who-can-start-something-in-claude-code.md)). A file tool has the written path in its input, so one through a link or `..` is asked for every time ([0055](0055-where-a-conversation-works.md#three-answers-to-a-request)). For a command it counts too, so a remembered yes ends when the command asks about another path.
- **A request is shown whole or not at all.** One whose input is longer than 1 MiB, or that the adapter doesn't understand, is refused, and Claude Code goes on.
- **A `Write` that is asked for shows what the file will say, and what it says now** if something is there, so that nobody takes a replaced file for a new one. A file above 256 KiB or one that isn't text and anything else that isn't a file are only named as there. **Flab looks only below the folder of the conversation or run, and through no link,** not even one that stays inside: the path comes from the agent, and nobody should see their other files in a request. Otherwise the request says that there is no preview. An input nested deeper than 100 is refused.
- **An `Edit` that is asked for shows the whole file before and after,** read under the same rules and limits, because ACP means that by a change, and only so the numbers of its lines are right. If Flab may not read the file, or Claude Code would change something else than exactly this text, the request has only the two texts that the tool was given. Then it says so, with `flab/part` in the `_meta` of the change. A test with the real `claude` compares what was shown with what the file says after the yes.
- **A request shows the folder,** as `cwd` in the input that is shown and compared, never in what goes back to `claude`. It comes from `system/init` at the start of each turn. After `EnterWorktree` or `ExitWorktree`, which change it without a question for folders under `.claude/worktrees/` ([worktrees](https://code.claude.com/docs/en/worktrees), 25 December 2026), and for every request of a subagent, it is `unknown`. A yes for the conversation is possible there too, because in Claude Code's terminal a rule counts for subagents and worktrees as well. It is for [exactly this command](0055-where-a-conversation-works.md#what-allow-here-is-for) then. Until 29 December 2026 Flab asked each time. What the result of these two tools looks like in stream-json wasn't recorded, so the adapter doesn't read it.
- **A question is a form** with a list and a field for your own words. Where nobody can fill it in, as in a run, Claude Code is told to go on and to say what it assumed.
- **Leaving plan mode is a request** like another, with the plan if Claude Code sends it.

### Limits

- **Processes can survive.** Flab signals nothing that `claude` started. On `SIGTERM`, Claude Code ends the process tree of a Bash command that runs ([headless](https://code.claude.com/docs/en/headless#stop-a-run-with-sigterm), 25 December 2026). That wasn't tried with the real program, nor was what becomes of commands in the background, of subagents and of MCP servers. When `claude` has to be killed, or ends by itself with an error, the engine's log says that they may still run.
- **Flab keeps which engine it is, not where the programs are.** The engine `claude` that Flab offers by itself is kept as `flab:claude`, and Flab and `claude` are found at each start, so an update breaks no conversation. A relative entry of the `PATH`, one inside the engine's folder and one of a project's packages don't count.
- **An engine of your own is started as you wrote it, or not at all.** Only `flab:claude` is looked up. A command from the settings can be a program that holds Claude Code back, such as a sandbox, so Flab never puts the plain `claude` in its place: not for a name that the `PATH` resolves, and not when the program is gone. Then the conversation says which program couldn't be started, and the message waits. A conversation from before `flab:claude` keeps the two paths that it was made with.
- **The `PATH` is yours.** An absolute entry counts for `flab:claude`, also one inside a repository of yours, as a tool like direnv adds it, when the conversation works elsewhere, such as in a private copy. A repository can't change the `PATH` of Flab by itself: your shell set it before Flab started, and direnv asks you for each file. Flab starts `git` and every other program by name in the same way, so a folder on the `PATH` that an agent can write to is a risk for all of them, and a rule for `claude` alone would protect little. Only the folder that the engine itself works in is left out, because there its agent could write the program that the next start finds. To be independent of the `PATH`, set `FLAB_CLAUDE` or name an engine with a full path in the settings.
- **Only what you typed can be a command.** A message that begins with `/` goes to the engine as it is, so that a skill runs. All that follows the name is given to the skill, which can put it into a shell command. So if cards go along, it gets only their numbers, on one line that a shell takes for a comment, and the agent reads them with `read_along`. A skill that runs without Flab's operations doesn't get them.
- **Everything else is said to be composed** (`client_composed`): a message with cards that isn't a command, and every prompt of a run. Claude Code then runs no `/name` and puts no file of an `@path` into it ([messages](https://code.claude.com/docs/en/agent-sdk/typescript#sdkusermessage), 25 December 2026). An `@path` of your own next to a card isn't expanded either. A `/name` that stands alone anywhere in a message also gives Claude Code your leave to run a skill that only you may start ([skills](https://code.claude.com/docs/en/skills#where-you-write-the-skills-name)). The adapter puts such a name into backticks there, also if you wrote it yourself. In [experiment 69](../experiments/0069-who-can-start-something-in-claude-code.md), a composed message with `/name` and `@path` started and put in nothing, and a name in backticks gave no leave.
- **A built-in command that you type is yours,** as in a terminal, for those that work with `-p`. `/clear` moves `claude` to a new session, and the next start would resume the old one with all that was cleared, so **the adapter doesn't pass on `/clear`, `/reset` or `/new`** and says to begin a new conversation. Following the new session id instead would keep the command, and isn't built. `/cd` isn't available with `-p` ([experiment 69](../experiments/0069-who-can-start-something-in-claude-code.md)). `/compact` wasn't tried.
- **What runs after a turn is said, and "Stop" ends the engine for it.** A command in the background doesn't hold the turn open. While it runs, the conversation says so and counts as working, and the engine isn't stopped for being idle. When the command ends, Claude Code begins a turn by itself: its text, tools, questions and tokens arrive, and the conversation says that it goes on by itself. In the record both belong to the turn before, which keeps its end. A message of yours waits in the adapter until it has ended, and the adapter says so (`flab/queued`) before it keeps it and before it passes it on. If the engine ends meanwhile, Flab says "Your message wasn't sent" only if it read everything that the adapter said and the message still waited by then. In every other case it says that it doesn't know. "Stop" in either case ends the engine, and Claude Code stops its commands when it ends. It could stop one command alone (`stop_task`), which Flab doesn't use. A process that a command itself left running is out of reach ([above](#limits)).
- **`EnterWorktree` leads out of the copy.** The new worktree is under the conversation's own repository. It is not in what Flab shows as changed or makes a branch of. Flab says that it is there, and names it before anything is deleted ([0088](0088-finding-and-deleting.md)).
- **`claude` lives on if the adapter is killed.** It then only sees its input close, and nothing ends it if it doesn't stop by itself.

### What starts without a question

The adapter runs `claude -p`, which never asks whether you trust the folder. As Claude Code's documentation said on 25 December 2026, a repository that you never trusted then gets ([what runs before you trust a folder](https://code.claude.com/docs/en/permissions#what-runs-before-you-trust-a-folder)):

- **run:** its hooks, its `env` block, helper commands such as `apiKeyHelper`, and every server in its `.mcp.json`, approved or not,
- **not used:** its `permissions.allow` rules and `additionalDirectories`.

Its `permissions.defaultMode` can't set `auto` or `bypassPermissions` ([permission modes](https://code.claude.com/docs/en/permission-modes#which-mode-a-session-starts-in), [`defaultMode`](https://code.claude.com/docs/en/settings-reference#permissions-defaultmode)). Other values count, so a repository can start you in `acceptEdits`, where files change without a question. `bypassPermissions` from your own settings counts too, and then nothing is asked at all. In a conversation that you begin on Flab's page, the mode of a repository never counts ([below](#full-access-in-a-conversation-that-you-begin)).

**Flab lets them run, and says which ones before.** Where you begin a conversation with Claude Code about a product, or a run, the page and the command line list the hooks, servers, helpers, variables and plugins of that repository, each with its file and its command. Of a variable they give only the name. Flab reads `.mcp.json`, `.claude/settings.json` and `.claude/settings.local.json`, as they are in your folder and in the commit that a copy starts from. A file that Flab can't read, or that is behind a link, is named as such. The engine's log has the same list from the folder in which `claude` starts, each time that it starts.

Why not something stricter, by the documentation of 25 December 2026 ([flags](https://code.claude.com/docs/en/cli-reference#cli-flags)):

| Option | Why not |
| --- | --- |
| `--setting-sources user` | It is what the documentation recommends for a repository that you don't know. But it also leaves out the project's own instructions, skills and rules, which are why a team has them there. |
| `--strict-mcp-config` | It also leaves out the servers that you set up yourself |
| `disableAllHooks` with `--settings` | It also turns off your own hooks, and servers still start |
| Flab asks for trust first | A run has nobody to ask, and what an agent may do is set by its harness ([0081](0081-every-way-of-working.md)) |
| Say nothing, as with OpenCode | OpenCode loads what a repository configures too, but Claude Code asks in a terminal, so people expect the question |

**You can choose the stricter way yourself:** an engine of your own in `settings.json` can start a program that adds these flags.

What this doesn't cover:

- For a new conversation the list is where you choose the place, behind a press, and nothing at the field speaks of it: it is a repository that you set up yourself, and a conversation asks for no more than a terminal would (changed on 29 December 2026). In the forms to start a run it is in sight: in the form of its own the button is below it, and "Next step" shows it above its buttons and waits until it is there. Until Flab has looked, or if it can't, it says so above the button, in a place that it keeps also when there is nothing to say. The list itself still moves the button when it arrives.
- It is said where you begin, and not again. If the repository changes later, a conversation that goes on starts what is there then, and only the log says so.
- A skill of the repository can allow tools without a question (`allowed-tools`), and can run commands when it is used. Flab doesn't list skills.
- A conversation that begins through Flab's HTTP API gets the list only if the client asks for it (`starts` of a product's place). An agent that makes a tool for you works in your own Flab repository, and there nothing is said.

**An agent can't add to this without a yes,** unless its mode never asks, as in a conversation with full access, or your rules allow the command that does it. Claude Code asks before it writes to `.mcp.json` and `.claude/`, also in `acceptEdits` ([protected paths](https://code.claude.com/docs/en/permission-modes#protected-paths)), so a worker in a run doesn't add a hook for the next one.

**A key is paid by use.** With `ANTHROPIC_API_KEY` set, `-p` always uses it ([authentication](https://code.claude.com/docs/en/authentication)), also for someone with a subscription. The adapter passes the variable on as it got it.

From part 3:

- **Mode, model and effort are config options.** The mode at the start is the one that Claude Code says it has, from the person's settings. Model and effort come from its settings, of which the adapter reads only what is applied, the default mode, and whether they let it ask nothing. The models to choose from are those that Claude Code lists, with its names and its descriptions without the prices. It says the model that it uses by its full name, and the adapter gives the name under which that one is listed, and `default` only if no other leads to it. ACP says the levels of effort only for the model in use, so the adapter puts those of the others beside them, as `flab/efforts` in the `_meta` of each. A change by Claude Code itself, such as leaving plan mode, and the model of an answer go into the record as `config_option_update`.

- **A mode is only offered where Claude Code takes it** ([experiment 130](../experiments/0130-the-real-engines-in-a-test.md#modes-of-claude-code)). Until 31 December 2026 the adapter offered all six in every session, and Claude Code then refused `bypassPermissions` in most of them.
  - **"Full access" (`bypassPermissions`) is there in every conversation that you begin on Flab's page** ([below](#full-access-in-a-conversation-that-you-begin)), unless Claude Code's settings switch it off or it runs as root. In any other session it is there if the session began in it, by the person's own Claude Code settings. It can then be left and chosen again. A session that was in plan mode begins in plan mode again after a restart, so there the adapter looks into the settings: it is offered if the person's own name it and those of the project name no other.
  - **"Auto" is there if Claude Code says that the model has it** (`supportsAutoMode`). With another model, Claude Code goes back to asking by itself, and the conversation shows that. A model that Claude Code doesn't list may lack it, and if the settings switch it off, Claude Code only says so when it is chosen. It is offered then, and the message is held.
  - **The other four are always there.**
  - **A conversation that has a mode which its session doesn't take any more** keeps it, and its messages wait, with the reason, until the person chooses another one. The page then offers what this session has, and shows the conversation's mode as one that can't be chosen now.

From the first piece of part 6, for every engine that offers a `mode` over ACP:

- **A conversation records and shows the mode,** from the moment its session opens, which is before the message is given to the engine, and again when the engine changes it. It is shown, and changed, [beside the model](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own): in the list by the engine's own name for it, and in the field by how much it asks. Before the session opens, the field says [what Flab knows of it](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own), and the first message waits if that was wrong. No mode is marked or warned of: whoever chose one meant it. An engine says how much a mode asks with `flab/asks` on the choice (`changes`, `files`, `never`, and `plan` and `refuses` for one that plans first and one that refuses what it would have to ask), which that and the end of the day need. Of one that says nothing of that, the choice has a description, and the list shows it between quotation marks.
- **A person can choose one of the modes that the engine offers,** also before the first message, from those that it had when it last ran. The engine gets it before the next message, and once: if it then goes on to another one by itself, that one stays. Choosing the first one again sets it again, because what counts is the mode, the list of modes and the model that the engine said last. If it doesn't take the mode, the message is held, as with a model.
- **The mode is set before the model, and looked at again after it.** The order is this one because a mode can bring a model of its own, as OpenCode's agents do. But Claude Code has `auto` only with some models. So a mode that is refused is tried again once the chosen model is in force, and one that the model took away is set again. If the two don't go together, the message is held and the mode stays chosen. A stage of a run fails with the reason if its file names such a pair. If it named no mode and had the person's own, it gets the usual one for writing files. The record names the mode that is in force after the model.
- **The mode is set again after a resume,** because `claude -p --resume` starts in the mode of the settings ([sessions](https://code.claude.com/docs/en/sessions#permission-mode-on-resume), 25 December 2026), or in plan mode after a turn in it. That counts for one that never asks too, because it was chosen for this conversation. Until 29 December 2026 the conversation went back to asking without a word. If a mode can't be set again, the conversation keeps it, and the message waits until the person chooses one: nothing goes out in the mode that the engine began with. A mode in which no message went out yet and that nobody chose isn't set again: the engine begins in its own, and the message waits if [the field said another one](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own).
- **An API key is said to be paid by use** (`flab/paidByUse`), from `apiKeySource` of `system/init`. That message comes with the first turn, so the line says it from the first answer on, not before.
- **After plan mode, the mode before it comes back,** and the request says which one. Allowing it sends `setMode` with that mode for this session along. A session that began in plan mode goes on in `default`, and so does one whose model lacks the mode before it. In a session that is loaded again, the mode in which `claude` begins isn't the mode before it, because that one is of the settings and needn't be the conversation's. Only one that was set or taken since then is, and without one it goes on in `default`. So a conversation whose mode is that of the settings goes on in `default` too, if nothing set its mode since the restart. The same goes for a new session of a conversation that already had a mode, such as one whose first message waited for another model. The runner says so with `flab/hadMode` in the `_meta` of `session/new`. It doesn't set the earlier mode first: the engine may not have it any more, plan mode may be all that the record has, and a mode of OpenCode can bring a model along. It also says when there is no plan ([experiment 67](../experiments/0067-the-adapter-with-a-real-claude-code.md)).

From part 4:

- **`flab mcp` goes to `claude` with `mcp_set_servers` over stdin,** with `alwaysLoad`. Its key is in no argument, and the adapter writes it nowhere. The session opens when `mcp_status` says that it is connected, or after 15 s without it. Whether Claude Code writes what it was given into its own session files or debug log isn't tried.
- **It is called `flab_` and the start of the session's id,** so that no server of the person or of a repository has the same name. Only the tools that this server lists as read-only run without a question, by their full names, and only if `claude` says that the server is the one that it was given (`dynamic`).

From part 5:

- **Subagents go to Flab in ACP's form:** `subagent_update` with the title and the state, under the session of whoever started it, and then their words and tool calls under a session of their own, whose id is their `agent_id`. A request of theirs comes under that session too, and its folder is `unknown`. `claude` gets `--forward-subagent-text`. Commands in the background aren't agents and aren't on the map. Tokens of a subagent aren't told.
- **A turn lasts until `claude` says that nothing works.** The adapter sets `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS=1` and `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING=1`, and holds its answer until `session_state_changed` says `idle` ([variables](https://code.claude.com/docs/en/env-vars), 25 December 2026). The answer carries `flab/settled`, so that the runner doesn't wait for silence ([0007](0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more)). A command in the background doesn't count. A message that you write meanwhile waits, and "Stop" ends the agents. The real program sent `idle` after the work of a subagent ([experiment 67](../experiments/0067-the-adapter-with-a-real-claude-code.md)). Without the state, the turn ends with its result, as before.

From the rest of part 6:

- **An installed `claude` is an engine without any setting.** Flab looks for it on `PATH`, when it starts. `FLAB_CLAUDE` names another one, and none if it is empty. An engine `claude` in `settings.json` wins.
- **Which engine and model you talk to is only yours** ([0101](0101-shared-and-yours.md)): `"conversation": { "engine": "claude" }` in `settings.json`, next to `tool_maker`. Without it, [the usual engine](0102-first-start-without-a-tour.md#settled-while-building). The page lets you choose for each new conversation and for each tool that an agent makes. A maker that is Claude Code gets `acceptEdits`.
- **Before the first message Flab says if Claude Code isn't signed in,** and Settings has its version, from `claude --version` and the exit code of `claude auth status`. Flab reads nothing else of it, and holds nothing back: how an agent asks is up to its harness.

From the first part of [H5](../plans/workspace-and-harnesses.md), how full the context is:

- **Both numbers come from `get_context_usage`** with `"detail": "summary"`, which asks no model: `totalTokens` and `maxTokens`. Until then the adapter passed on the largest `contextWindow` of `modelUsage`, which can be larger than what the session has ([experiment 133](../experiments/0133-how-full-an-engine-says-its-context-is.md)).
- **It asks once after each `result`,** also of a turn that Claude Code began by itself. So it repeats no more than turns do, and nothing asks by a clock.
- **No turn waits for the answer.** It goes out as a `usage_update` of its own. The one that comes with the turn's end has only the cost, and what was said before holds until the answer is there. If Claude Code can't say, the size is unknown. An answer of before another model, or of before a summary, is thrown away.
- **A summary in the middle of a turn** (`compact_boundary`) takes back what was said: it is too much then, and the turn's end asks again.
- **A summary is passed on in ACP's words,** as a `compaction_update`, also one that you asked for with `/compact`.
- **A limit that stops a turn is in the error of that turn,** as `flab/limit` with `resetsAt`. Claude Code says it in a `rate_limit_event`, which it sends only to somebody with a subscription. Only one with the status `rejected` counts. A warning before the limit isn't shown.
- **Each of these updates has a mark,** `flab/context` in `_meta`. A record without it is from the time of the window of a model, so its size isn't taken.
- **A command's name is passed on whole or not at all,** because a cut one can't be sent. Its description keeps its beginning, up to 500 characters.
- **Not on a press.** That would need a way from the page to the engine, and an engine that ended for being unused would have to start again. What a press shows is what was said after the latest turn.

### Full access in a conversation that you begin

Decided by the owner on 2 January 2027. Before, Flab never started `claude` with an option that allows more, and a new conversation had the mode of its settings.

**With full access, the agent's commands run with all rights of your account, also outside the private copy, and nobody is asked first.** The copy keeps work apart. It never was protection.

A conversation that a person begins in the field on Flab's page has, in this order:

1. the mode chosen in the field,
2. the one that the person [chose last with this engine](0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own),
3. the default mode that their own Claude Code settings or their organisation's name,
4. full access.

**One that makes a tool or a workspace is no exception** (the owner, on the same day): "Ask an agent", "Ask for a change" and "Change with an agent". Full access is for the agent while it works. What Flab checks before a tool is kept, and what the finished tool may do, is as it was.

The remembered one comes before the settings because it is the later choice, and it was made here. The settings come before full access because whoever wrote a default there has said what they want. **The `defaultMode` of a repository counts for none of it:** it doesn't widen anything, and doesn't make a conversation ask more than the field said either.

- **How:** the adapter starts `claude` with `--allow-dangerously-skip-permissions`. The session then begins in its usual mode, and takes `bypassPermissions` when it is told to, before the first message ([experiment 172](../experiments/0172-full-access-without-beginning-in-it.md)). The other modes are as without it. Only the runner says that a conversation may have it, from what the core wrote down when a person began it.
- **A narrower rule wins.** `disableBypassPermissionsMode` in any of Claude Code's settings switches full access off, also in those of a repository, which can narrow and not widen. As root, `claude` doesn't start with the option, so the adapter starts it once more without. In both cases the conversation begins in the mode that Claude Code takes by itself, the field shows that one, and the message goes.
- **Your `deny` and `ask` rules stay,** because Claude Code keeps them in this mode too. So do its questions before a few commands that remove a home or a root folder, and the questions that an agent asks you.
- **A repository can't set it from within.** A hook of a repository can answer an approval and set a mode with it, and with the option `claude` follows. If the mode becomes `bypassPermissions` and nobody chose that here, or allowed a plan in this turn after which it comes back, the adapter sets the one before again and writes it in the log. If Claude Code doesn't say by the end of the turn that it went back, the field shows full access until it does. What the same answer of the model had already started may have run by then, as a hook runs commands by itself anyway.
- **Nothing else gets the option:** not a run or a stage of a factory, an automation, or a conversation that the command line, a program, a tool or an agent begins. Their mode is as it was. Nobody but a person on Flab's page can give a conversation full access: for everyone else the core refuses it.
- **A conversation that was there keeps its mode,** after a restart and after an update. Its list now offers full access too.

### Full access where the engine has none

Decided by the owner on 2 January 2027, for the same experience with OpenCode. It has no mode that asks nothing, and its own config could only force it above the person's rules ([experiment 172](../experiments/0172-full-access-without-beginning-in-it.md#opencode)).

**So Flab answers.** While a conversation has Flab's "Full access", Flab says yes to each approval that the engine asks for, and no card appears. It is for every engine that offers no mode that asks nothing, and not for OpenCode by name. An engine that has one uses its own. The order, the remembering and who can choose it are [the same](#full-access-in-a-conversation-that-you-begin), and everybody else is refused it, also before the engine was heard.

- **The engine stays in the mode that it is in,** for OpenCode "Build". Choosing one of its modes ends full access. In "Plan" nothing is answered for you.
- **The yes is for this once, never "always".** So nothing of it is written into the engine, and the next request after you chose another mode is a question again, also in the middle of a turn. If an engine offers no yes for once, you are asked.
- **What you forbid stays forbidden.** A `deny` rule refuses before there is a request.
- **What you want to be asked isn't asked with full access.** This differs from Claude Code. OpenCode's request is the same for a rule of yours as for one of its own, and it doesn't say which rule it was. Choose "Build" to be asked what your rules name.
- **Only what the engine sends as an approval is answered.** An agent's questions to you, Flab's own before a push, a pull request or deleting, and everything that isn't clearly an approval still come to you.
- **The conversation shows the step** with what ran, as in each other mode. Its record says that full access allowed it (`permission.allowed`), where a person's answer has `permission.answered`.
- **A question that is open when you choose full access stays open** until you answer it.
- **"End of the day" begins as the engine does,** also when you press its button, because it has no field that would say the mode. That goes for Claude Code too.

### What changes something in Flab

`write_notes` and `add_below` are the only operations of Flab's that change something, for a conversation on a goal ([0031](0031-operations-for-agents.md#two-operations-that-write)). They say so, so they aren't among those that only read.

- **The adapter knows these two by name.** It allows them only as `mcp__flab_<session>__write_notes` and `mcp__flab_<session>__add_below`, and only from the server that Flab gave. Any other tool, also one with nearly the same name, is a question for the person.
- **It looks up the person's yes at each request,** in Flab's files, and keeps nothing. Then it answers without a question.
- **Without the yes, it refuses and says how to get it.** A question to the person would promise something that "Allow once" can't give: the yes is for the goal, and it is on the page.
- **`flab mcp` decides again,** while nobody can take the yes back. So nothing depends on the adapter: where Claude Code never asks, or runs a tool some time after the answer, the operation itself refuses.
- **Notes on a card are never a command.** The message is marked as composed by a program, and a `/name` in them is put in backticks, as on every card.

## To decide

The adapter is built as recommended. The first point is still to do.

1. **Ask Anthropic before Flab is published,** whether a program like Flab may start the person's `claude` with their subscription, and under which terms. Recommended: yes, ask, and build in the meantime.
2. **What a Claude worker in a run may do.** The mode of its file. Without one, the mode in the person's own Claude Code settings if that is `auto` or `bypassPermissions`, and otherwise `acceptEdits`, with commands as far as those settings allow them. Until 29 December 2026 it was always `acceptEdits`: a run then stopped at a command that the same person's Claude Code would have run ([Security](../security.md)). **What you risk now:** if your Claude Code asks nothing, a run on a ticket that a stranger wrote asks nothing either, as when you paste that ticket in a terminal. A run on a stranger's branch stays with `acceptEdits`. A repository can't choose such a mode for you: Claude Code 2.1.358 ignored `auto` and `bypassPermissions` in a project's settings, and followed them in the person's own (tried on 29 December 2026). So a reviewer that may not write has to say `plan`.
3. **Whether Flab starts Claude Code with the person's own settings.** Recommended: yes, and Flab shows the mode.

## See also

[0007](0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab) · [0055](0055-where-a-conversation-works.md#three-answers-to-a-request) · [ACP research](../research/acp.md#claude-code)
