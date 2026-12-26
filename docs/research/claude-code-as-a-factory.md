# Claude Code as a factory

Read on 25 December 2026 · About [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is), [0081](../decisions/0081-every-way-of-working.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)

Claude Code can now hand work to many agents, on your computer and in Anthropic's cloud. In **Projects**, one conversation coordinates threads, much like a foreman. This page is about what another program can see and do there. Nothing was tried with a sign-in: no session was started, listed or resumed.

**How sure:** **D** documented by Anthropic, **H** seen in `claude --help` of the installed 2.1.358, **O** reported by others, **U** unknown.

## What it means for Lab

- **There is no door to see cloud sessions or Projects.** We found no API, command or webhook that gives a person's own program the list of them, their state or their questions. The Forkline way of [0084](../decisions/0084-forkline-on-the-map.md) can't be built for Claude today.
- **What comes back can be seen:** branches and pull requests on the Git host.
- **Local background sessions can be seen** with one documented command. It is a research preview, and says little about each.
- **Writing into a known cloud session is documented.** Reading its answer, answering its permission prompts and stopping it are not.
- **Lab's own value is across vendors:** one place for Claude, Forkline and local agents, and checks that the author of a change didn't run.

## What exists

| | Who coordinates | Runs | Leaves | Who may use it | Cost |
| --- | --- | --- | --- | --- | --- |
| [Cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web): `--cloud`, `--teleport`, the web, phone and desktop | You, one session for each task | Anthropic's machines, or your organization's runners (`--environment`) | A branch, and a pull request when asked | Pro, Max, Ultra, Team, Enterprise with a Claude Code seat | Plan usage, no charge for the machine |
| [Projects](https://code.claude.com/docs/en/claude-projects) | A conversation that starts threads | Threads in the cloud, or on your computer through Remote Control | A branch and pull request for each thread, files, memory | **Public beta**, same plans, rolling out. One user for each project. Cloud code from github.com only. | Plan usage, faster than one session |
| [Scheduled tasks](https://code.claude.com/docs/en/routines), formerly routines | A schedule, an HTTP call or a GitHub event | Cloud | A new session, `claude/` branches | **Research preview** | Plan usage, hourly limits |
| [Background sessions](https://code.claude.com/docs/en/agent-view): `claude --bg`, `claude agents` | You | Your computer, under a supervisor process | Changes in a worktree of its own | **Research preview** | Plan usage for each |
| [Subagents](https://code.claude.com/docs/en/sub-agents) | The session's agent | Inside the session | A report to the agent | All | Usage of the session |
| [Agent teams](https://code.claude.com/docs/en/agent-teams) | A lead, with a task list and mail between members | Your computer | Changes in the shared folder | **Experimental**, off unless `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` | Much more: each member is a session |
| [Workflows](https://code.claude.com/docs/en/workflows) | A script that Claude writes | Inside the session | A result, the script | Paid plans, API and cloud providers. On Pro you turn it on. | Much more |
| [Remote Control](https://code.claude.com/docs/en/remote-control) | You, from another device | Your computer; claude.ai only shows it | Nothing of its own | Claude plans, not API keys. Team and Enterprise: an Owner turns it on. | Plan usage |

All **D**. The Agent tool also has `isolation: "remote"`, which returns a cloud session's URL. We saw it only in the [types of the SDK](https://code.claude.com/docs/en/agent-sdk/typescript): when it happens is **U**.

## What a program may read

| Door | Gives | Sign-in | How sure |
| --- | --- | --- | --- |
| [`claude agents --json`](https://code.claude.com/docs/en/agent-view) (`--all`, `--cwd`) | Sessions of this computer: id, folder, name, `state` (`working`, `blocked`, `done`, `failed`, `stopped`), `status`, `waitingFor`. **No** parent, messages, question text, cost or pull request. No cloud sessions. | None of its own | D, H. "The supported way" to read state from a script. Preview. |
| `claude logs <id>` | A session's recent terminal output, as text | | D, H. Not data. |
| Stream of a `claude -p` that you started | Subagents, their words and state ([experiment 64](../experiments/0064-can-claude-code-be-an-engine.md)) | The person's | D, tried |
| [Hooks](https://code.claude.com/docs/en/hooks): `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle` | Events, pushed. They need an entry in the person's or the repository's settings. | | D |
| [OpenTelemetry](https://code.claude.com/docs/en/monitoring-usage) | Events and cost with `agent_id` and `parent_agent_id`. It needs a receiver, and isn't a state. | | D |
| [Compliance API](https://platform.claude.com/docs/en/manage-claude/compliance-sessions) | Transcripts of an organization: local Claude Code sessions, and Projects with their threads. **Not** ordinary Claude Code cloud sessions. No link from a local thread to its project. | Enterprise, an organization's compliance key | D. For compliance staff, not for a person's screen. |
| [Enterprise Analytics API](https://code.claude.com/docs/en/analytics) | Usage and cost for each user | Enterprise, a key of the Primary Owner | D. No sessions. |
| The Git host | Branches and pull requests. Claude adds the session's link to commits and pull request text unless [`attribution.sessionUrl`](https://code.claude.com/docs/en/settings-reference) is off. | The Git host's | D. The link is an instruction to the model, so it can be missing. |
| A list of cloud sessions or Projects for a program | | | **None found** |

Claude itself can list its cloud sessions from a session that is connected to Remote Control ([cross-session messaging](https://code.claude.com/docs/en/cross-session-messaging)). That is a tool for the model, not an interface for a program, and what a model writes isn't a record.

### Managed Agents is another product

[Claude Managed Agents](https://platform.claude.com/docs/en/managed-agents/overview) has what Lab would want: sessions, [threads with `parent_thread_id`](https://platform.claude.com/docs/en/managed-agents/session-threads), states, an event stream, questions that wait (`requires_action`), interrupt, and a budget. It is in beta (**D**).

It is **not a way to Claude Code**. It takes an API key, is billed by [tokens and running time](https://platform.claude.com/docs/en/about-claude/pricing), and runs agents that you define in the API. We found no statement that it lists anything from claude.ai, and the [fire endpoint's page](https://platform.claude.com/docs/en/api/claude-code/routines-fire) says that Claude Code's cloud is a separate product surface. It is the better door only for someone who wants "Claude agents in a cloud" and pays by the API.

## What a program may do

| | Cloud session or thread | Background session on this computer |
| --- | --- | --- |
| Start | A scheduled task's [`/fire`](https://platform.claude.com/docs/en/api/claude-code/routines-fire): one token for each task, returns id and URL, reads nothing, **experimental**. `claude -p … --environment ccpool_…` with JSON: self-hosted runners only, beta, Team and Enterprise. `claude --cloud "…"` is documented for a terminal; `-p` refuses it. A Projects thread: **none found**. | `claude --bg "…"` prints the id (D, H) |
| Send a message | `claude -p "…" --cloud <id> --output-format json` queues it and says `ok` (D). It needs the `claude.ai` sign-in, which lasts 30 days at most. | **None found** for a program. `attach` and agent view are for a person. |
| Read the answer | **None found** | `claude logs`, as text |
| Answer a question | A follow-up message can be sent. Whether it counts as the answer is U. Permission prompts: on claude.ai. | A person, in `attach` or agent view |
| Stop | **None found** for a program. On claude.ai: archive, delete, pause a project. | `claude stop <id>`, `claude rm <id>` (D, H). Lab may use them only for sessions that it started ([0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started)). |
| Bring it here | `claude --teleport <id>`: interactive, needs a clean checkout and a pushed branch (D, H) | `claude attach <id>` |

## Terms

From [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance) (read 25 December 2026):

- "OAuth authentication is intended exclusively for purchasers of Claude Free, Pro, Max, Ultra, Team, and Enterprise subscription plans and is designed to support ordinary use of Claude Code and other native Anthropic applications."
- "Anthropic does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users. Moreover, developers may not collect, store, or intermediate Claude.ai credentials or session tokens".
- It does not "prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription".

From the [Consumer Terms](https://www.anthropic.com/legal/consumer-terms), effective 8 October 2025, about what you may not do:

- "Except when you are accessing our Services via an Anthropic API Key or where we otherwise explicitly permit it, to access the Services through automated or non-human means, whether through a bot, script, or otherwise."
- "To crawl, scrape, or otherwise harvest data or information from our Services other than as permitted under these Terms."

Our reading, not legal advice: running the documented commands of the person's `claude` is what the documentation offers to scripts. Calling claude.ai's own addresses with the person's token is not allowed. Whether Lab is a product "running Claude Code", which asks for the [Commercial Terms](https://www.anthropic.com/legal/commercial-terms), is the open point of [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#to-decide). Teams and Enterprise fall under the Commercial Terms.

## Only by undocumented means

None of these is recommended.

| What | Why not |
| --- | --- |
| The addresses that the CLI itself uses for cloud sessions, such as `/v1/code/sessions`, with its token. [Others do this](https://github.com/kaperkunde/claude-sessions-mcp) (**O**) and call it undocumented. | The terms above, and it can break with any release |
| Reading claude.ai's pages in a browser | The same |
| `~/.claude/jobs/`, `daemon/roster.json` | "Not a stable interface" |
| Transcripts in `~/.claude/projects/` | The format "is internal to Claude Code and changes between versions" ([sessions](https://code.claude.com/docs/en/sessions)) |
| Writing into another session's socket or a teammate's mailbox | Only a session's own socket is described. Team files are Claude Code's to write. |

## The local side

| | What says it runs | How stable |
| --- | --- | --- |
| Background and interactive sessions | `claude agents --json` | The supported way, in a preview |
| Subagents of a session that Lab runs | The stream | Documented; Lab names tried versions |
| Subagents of other sessions | Hooks, or files under `~/.claude/projects/` | Hooks yes, files no |
| Agent teams | `~/.claude/teams/{team}/config.json` and `~/.claude/tasks/{team}/` | Experimental. The documentation names the files, but no command. The config goes away with the lead. |
| Workflows | `/workflows`, the stream, `workflow.run_id` in OpenTelemetry | No command from outside |

**U:** whether `claude agents --json` starts the supervisor, lists teammates, or lists `claude -p` sessions such as Lab's own.

## Options for Lab

Sizes are changed lines with tests, estimated.

| | You see and can do | Door, and how sure | Size | There already | What can break it |
| --- | --- | --- | --- | --- | --- |
| **a. Subagents of a conversation in Lab** | They are on the map, live, with questions and Stop | The stream: good | [Step 27](../plans/wave-4-the-working-day.md#step-27-claude-code) part 5, 700, planned. Links to cloud sessions that it launches: 200 more. | The map, `lab/agent` | New versions. The cloud link rests on SDK types. |
| **b. Background sessions on this computer** | Which work, ask or are done, and where. Copy `claude attach <id>`. No talk, no Stop. A flat list. Teams not. | `claude agents --json`: fair | 350 | Connections that give agents (step 23b) | The preview changes. Lab's own sessions may show twice. |
| **c. Cloud sessions and Projects as a connection** | As Forkline: tree, conversation, answers | **No door.** Compliance API only for an Enterprise's compliance staff. | 2,000 or more | The map and the strip | It can't be built as wanted |
| **d. A stage of a Lab factory in Claude's cloud** | A run starts work there, you follow the link, Lab's checks judge the branch | Fire endpoint: experimental, can't tell when it is done, only a branch can | 1,200 | Factories, runs, private copies | The preview; a task that doesn't push as asked. It is "Run" of 0081, after V1. |
| d2. The same with Managed Agents | Full: tree, talk, stop, cost | API: good | 2,000 | The map | Another product and bill, not Claude Code |
| **e. Pull requests and links** | "Claude in the cloud" on a pull request, its state and ticket, a link to the session | The Git host: good. The session link can be missing. | 200 | GitHub tickets give pull requests and their state | Only what reached a pull request. No questions. |
| e2. A message into such a session | Write to it from Lab. No answer comes back. | `--cloud <id> -p`: documented | 200 more | The press of [0084](../decisions/0084-forkline-on-the-map.md) | Its sign-in runs out |
| f. A Claude conversation in Lab is the foreman | You talk to it in Lab. It starts work in the cloud and asks how it stands with its own tools. Lab shows the results of these calls, not only what it says. | The stream: good. Whether a `claude -p` has these tools: **U**, to try. | 300, unsure | Step 27 | Only as fresh as its last question. The tools can change. |

## What Lab can add

| Idea | Real? | What Claude already does |
| --- | --- | --- |
| One map for Claude, Forkline and local agents | **Partly.** Lab's conversations, background sessions, Forkline, OpenCode. Not Claude's cloud. | Agent view lists local sessions; claude.ai its own. Neither shows other vendors. |
| What needs you, in one list | **Partly**, the same limit. Real across vendors. | "Needs input" in agent view, "Waiting on you" in Projects, push to the phone |
| One work item from ticket to pull request | **Yes**, through the tracker and the Git host, whoever did the work | Ticket tools as connectors; no view across vendors |
| A factory's checks judge what any of them made | **Yes, the strongest.** Run the product's checks on the branch, independent of the author. Running a branch from elsewhere on your computer needs a press. | CI, auto-fix, Code Review: its own agents, or your CI |
| Claude against another engine on the same task | **Yes**, V2 (cases and experiments) | Only Claude against Claude |
| Cost and time over all | **Time yes, money mostly no.** A subscription has no price for a session, and cloud sessions give nothing. | A usage page, spend reports for organizations |
| A foreman that starts with a ticket's context | **Yes** in Lab. For Projects only "copy the brief". | Connectors can read the ticket |
| Workspaces that a team shares | **Yes**, already ([0101](../decisions/0101-shared-and-yours.md)) | A project and a scheduled task belong to one person. Claude Tag is the shared one, in Slack. |
| New: a review queue | **Yes.** Every agent's pull requests that pass the product's checks and wait for you | Each tool lists its own |
| New: a Git host or a machine that Claude's cloud doesn't reach | **Yes.** Lab works where your repository is | Projects: github.com only |

## Recommendation

**Say it plainly: Lab can't show Claude's cloud factory live, because Anthropic gives no door for it.** It can show what comes out of it, and judge it.

| When | What |
| --- | --- |
| V1 | Finish step 27, with part 5: Claude's subagents on the map (option a) |
| Smallest piece worth it | **e:** recognize Claude's pull requests and link them to their sessions and tickets. About 200 lines, every plan, no new sign-in, Projects included. |
| Next | Run the product's checks on such a branch, after a press (about 500 lines, not estimated closely). Then b, if background sessions are used. e2 if wanted. |
| To try | f, in the trial of step 27 with the real program: which tools for cloud sessions a `claude -p` has. It is the only way that we see to a foreman of Claude's with its workers in Lab. |
| Later | d as part of "Run" of 0081. Comparing engines in V2. |
| Not | Undocumented addresses, reading `~/.claude`, the Compliance API, team files. Managed Agents only if somebody wants to pay by the API for cloud agents. |

Ask Anthropic for a documented, read-only list of a person's cloud sessions and projects with state and parent. Look again when it exists, or when Projects leaves beta.

## Not read, not tried

- Nothing with a sign-in. Whether a cloud thread's pull request carries the session link and a `claude/` branch wasn't tried.
- Whether `claude --cloud "…"` works from a program without a terminal, and what `--teleport` does there.
- The help center, the prices of the plans, the Agent SDK for Python, and the pages on Claude Tag.
- Whether the fire endpoint's session can be messaged with `--cloud <id>`. The id has the form that the command takes.

## Sources

Linked where used. All read on 25 December 2026. The documentation pages carry no date of their own, and these features change weekly. Also: the [redesigned Projects in beta](https://claude.com/changelog/claude-code-projects-redesigned-beta), 17 September 2026.
