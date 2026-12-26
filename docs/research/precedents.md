# What other tools do

**Status:** reference, written down on 23 December 2026. These are examples to learn from, not decisions. Decisions are in the [design documents](../architecture.md).

Most of this was collected for [the earlier design](earlier-design.md) on 21 and 22 December 2026 (earlier design repository, commit 3b5a57d, the `*-research.md` and `*-study.md` files and the decision records). The "For Lab" column is new and is judged against the current design.

**How far to trust it**

- Everything here comes from **reading documentation**. Only Node and FFmpeg were also tried, and only for one question each. See the [technical findings](earlier-design.md#technical-findings).
- **✓** means the page was opened again on 23 December 2026 and still supports the main point. Rows without it rely on the earlier notes.
- All links responded on that day, except Canva's, which refuses automated requests. "Latest" and "stable" pages change, so check again before you build on one.

## Where each topic helps

| Topic | Step in the [plan](../plan.md) |
| --- | --- |
| [Arranging a workspace](#arranging-a-workspace) | 2 Themes and shell, 18 Arranging |
| [Extension points](#extension-points) | 7 Loading, 8 Working together, 12 Tools workspace |
| [Panels and data](#panels-and-data) | 3 Blocks, 10 Panels |
| [Linking tools](#linking-tools) | 8 Working together, 18 Arranging |
| [Sharing and overriding layouts](#sharing-and-overriding-layouts) | 12 Tools workspace (your copy of a tool), Later |
| [Experiments and evaluation](#experiments-and-evaluation) | V2 |
| [Attention and supervision](#attention-and-supervision) | 14 Work items, 16 Today, 17 Runs and Factories, V3 |
| [Trust and isolation](#trust-and-isolation) | 9 Named commands, 11 Operations for agents, 13 Conversation, V3 |
| [Durable work](#durable-work) | 1 Core, 13 Conversation, V3 |
| [Factory definitions](#factory-definitions) | 17 Runs and Factories, V2, V3, Later |
| [UI layouts](#ui-layouts) | 2 Themes and shell, 4 Join, 13 Conversation, 16 Today |
| [Visual editors](#visual-editors) | V2 (drawing factories by hand) |
| [Shared formats](#shared-formats) | 8 Working together (new kinds), Later |
| [Different machines](#different-machines) | 20 First start, V3, Later |

## Arranging a workspace

| Tool | What it does | For Lab |
| --- | --- | --- |
| Blender [workspaces](https://docs.blender.org/manual/en/latest/interface/window_system/workspaces.html) ([4.3](https://docs.blender.org/manual/en/4.3/interface/window_system/workspaces.html)), [areas](https://docs.blender.org/manual/en/latest/interface/window_system/areas.html), [tools](https://docs.blender.org/manual/en/4.5/interface/tool_system.html) | A workspace arranges areas, and each area holds an editor. It remembers the active tool per workspace and mode. | Name a workspace after a task. Keep "a panel" and "what the mouse does inside it" apart. |
| [Affinity Studios](https://www.affinity.studio/help/workspace-about-studios/), [sharing them](https://www.canva.com/design-school/courses/affinity-essentials/) | A studio groups tools and panels for one task. You can mix tools and share the arrangement. The document stays open when you change studio. | The model for Lab's studios: any tool fits in any studio. If a tool can't be used, say which input is missing. |
| [Obsidian workspaces](https://obsidian.md/help/plugins/workspaces) | Saves and restores layouts by name | Bring back exactly what you had |
| VS Code [custom layout](https://code.visualstudio.com/docs/configure/custom-layout) | Parts of the window can be moved, split and hidden | Let one item grow while the current task stays visible |
| [Zed](https://zed.dev/features) ✓ | Following a colleague happens in one pane. You move freely in the others. | Following belongs to a panel, not to the whole window |
| JupyterLab [running panel](https://jupyterlab.readthedocs.io/en/stable/user/running.html) | Kernels and terminals can outlive their tabs, and one panel lists what is running | Closing isn't stopping. Always have one place that shows what runs. |
| W3C [dragging](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html) ✓ | Everything that works by dragging also needs a way with single clicks | Move, split and swap also work with buttons and keys. This matters at phone width. |

## Extension points

| Tool | What it does | For Lab |
| --- | --- | --- |
| VS Code [contribution points](https://code.visualstudio.com/api/references/contribution-points) | A manifest declares views and commands before any code runs | Read `extension.yaml` to list, check and explain a tool without starting it |
| VS Code [extension hosts](https://code.visualstudio.com/api/advanced-topics/extension-host) ✓ | An extension runs locally, in the browser or on a remote machine | Always say where something runs. More places mean more to test, so start with one. |
| [Grafana plugin types](https://grafana.com/docs/grafana/latest/administration/plugin-management/plugin-types/) ✓ | Data sources, panels and apps are different plugins | A panel works with any source. The author of a panel never needs the source's credentials. |
| [Grafana backend plugins](https://grafana.com/developers/plugin-tools/key-concepts/backend-plugins) ✓ | Each backend plugin is a separate process that talks to the server over RPC. If it crashes, the server doesn't. | Supports one small program per connector |
| [Backstage extensions](https://backstage.io/docs/frontend-system/architecture/extensions/) ✓ | Inputs and outputs refer to shared, typed data. An extension sees only the inputs it declares. | Check that connections fit before loading. Use plain data, so authors aren't tied to one language or build. |
| [Neovim remote plugins](https://neovim.io/doc/user/remote_plugin/) ✓ | Plugin hosts for other languages are loaded only when one is needed | Many installed tools shouldn't slow down the start. Lab's tools do nothing until opened. |
| Obsidian [events](https://docs.obsidian.md/Plugins/Events), [guidelines](https://docs.obsidian.md/plugins/releasing/guidelines) | What a plugin registers is cleaned up when it unloads | Group a tool's subscriptions and commands, and remove them together. Runs aren't part of that group. |
| [OpenCode plugins](https://opencode.ai/docs/build/plugins), [GUI part](https://opencode.ai/docs/build/plugins/gui) ✓ | One package can hold server and interface parts. The GUI part is experimental and may change between releases. | Don't make Lab depend on another product's interface. An OpenCode plugin that opens the current work in Lab could come later. |
| [CodeMirror](https://codemirror.net/examples/config/) ✓ | Many extensions can feed one setting. Order and precedence decide the result. | Say for each extension point whether results add up or one wins. Never let the installation order decide. |
| JupyterLab [documents](https://jupyterlab.readthedocs.io/en/stable/extension/documents.html) ✓, [widget extensions](https://jupyterlab.readthedocs.io/en/stable/api/interfaces/docregistry.DocumentRegistry.IWidgetExtension.html) | Data, file handling and view are separate. An extension attaches to one view and can be removed from it. | A tool that breaks in one panel shouldn't affect another panel with the same data |
| JetBrains [optional dependencies](https://plugins.jetbrains.com/docs/intellij/plugin-dependencies.html) ✓ | A plugin still loads when an optional dependency is missing, without that part | A tool without its connector shows what's missing and keeps the rest |
| JetBrains [Plugin Verifier](https://plugins.jetbrains.com/docs/intellij/verifying-plugin-compatibility.html) | Checks a plugin against a list of releases | `lab check` could test your tools against a new version of Lab |
| [Kubernetes custom resources](https://kubernetes.io/docs/concepts/extend-kubernetes/api-extension/custom-resources/) | New types get the same storage and API as built-in ones | Kinds from extensions work like Lab's own. A constantly correcting controller doesn't fit, because other systems own their state. |

## Panels and data

| Tool | What it does | For Lab |
| --- | --- | --- |
| Grafana [data in panels](https://grafana.com/developers/plugin-tools/how-to-guides/panel-plugins/read-data-from-a-data-source) | A panel receives typed fields, whatever the source | Blocks take rows with typed columns, and nothing about where they came from |
| Grafana [variables](https://grafana.com/docs/grafana/latest/visualizations/dashboards/variables/), [dashboard controls](https://grafana.com/docs/grafana/latest/visualizations/dashboards/build-dashboards/create-dashboard/dashboard-controls/) | One filter at the top applies to many panels | A studio can share a product or a period. Show it where everyone can see it. |
| Grafana [Scenes activation](https://grafana.com/developers/scenes/advanced-activation-handlers) ✓ | Work starts when an object is shown, and is cleaned up when it's removed | Hidden panels stop their queries |
| [Port](https://www.docs.port.io/interface-builder/overview/) ✓ | Pages show services and incidents, with buttons that start a workflow | A list plus an action is already useful. The action needs a clear target and its own permission check. |
| [Cursor canvases](https://cursor.com/blog/canvas) ✓ | An agent builds an interactive view from a library of ready components, and it stays next to the other tools | Good blocks make good generated tools. Supports "say what you're missing". |
| [Process mining](https://learn.microsoft.com/en-us/power-automate/process-mining-visualize) in Power Automate ✓ | Groups cases by the path they took, and counts loops and rework | A view of runs by path: which stage sends work back, and how often. Also a way to find a process in what a foreman did. |

## Linking tools

| Tool | What it does | For Lab |
| --- | --- | --- |
| Grafana [events](https://grafana.com/developers/plugin-tools/how-to-guides/panel-plugins/subscribe-events), [Scenes behaviors](https://grafana.com/developers/scenes/advanced-behaviors) | Panels subscribe to events. A shared cursor can be limited to a group of panels. | Share a selection inside a studio, not everywhere. Send the final selection, not every mouse move. |
| Grafana [data links and actions](https://grafana.com/docs/grafana/latest/panels-visualizations/configure-data-links/) | A value can open a link or trigger an action | Keep "show me" and "do this" visibly different |
| [Node-RED wires](https://nodered.org/docs/user-guide/editor/workspace/wires) | Connections are drawn, and a node can be inserted into one | Good for an overview of connections. Nobody should have to draw one to see a test result. |
| Node-RED [loop protection](https://nodered.org/docs/user-guide/handling-errors) ✓ | The runtime breaks error messages that go round in a loop | Refuse connections that form a loop, and also stop loops while running |
| [Apple Shortcuts](https://support.apple.com/en-ie/guide/shortcuts/apd4618db957/ios) | Converts content between types automatically | Convenient, as long as nothing is lost. If a conversion changes the meaning, ask. |
| VS Code [custom editors](https://code.visualstudio.com/api/extension-guides/custom-editors) ✓ | Several views of a file share one document model | Two tools on the same note see each other's edits. Scroll position and zoom stay private. |

## Sharing and overriding layouts

| Tool | What it does | For Lab |
| --- | --- | --- |
| [Kustomize](https://kubernetes.io/docs/tasks/manage-kubernetes-objects/kustomization/#bases-and-overlays) ✓ | A base knows nothing about the overlays that change it | A team can publish a studio without seeing anyone's personal version |
| Kubernetes [server-side apply](https://kubernetes.io/docs/reference/using-api/server-side-apply/) ✓ | Records who owns each field and reports conflicts | Remember which settings you chose, and show "mine" or "original" |
| Unity [prefab overrides](https://docs.unity3d.com/2022.3/Documentation/Manual/PrefabInstanceOverrides.html) ✓ | An instance keeps its link to the original, and its own changes win | A softer option than a full copy when you change one of Lab's tools |
| Blender [library overrides](https://docs.blender.org/manual/en/3.1/files/linked_libraries/library_overrides.html) ✓ | Overrides must be matched again when the original changes structure | Changes that no longer fit are kept aside, never deleted |
| Grafana [library panels](https://grafana.com/docs/grafana/latest/dashboards/build-dashboards/manage-library-panels/) ✓ ([newer page](https://grafana.com/docs/grafana/latest/visualizations/dashboards/build-dashboards/manage-library-panels/)) | A change reaches every place that uses the panel. You can unlink one. | Make unlinking easy. Something that can run commands shouldn't change without a review. |
| Grafana [snapshots](https://grafana.com/docs/grafana/latest/visualizations/dashboards/share-dashboards-panels/) ✓ | Removes queries and links, and keeps the visible data | Sharing a layout and sharing what it shows are different. A picture can still leak. |
| [Copier](https://copier.readthedocs.io/en/stable/updating/) ✓ | Updates a generated project to a newer template, using versions in Git | Keep the version you started from. Without it there is nothing to compare with. |
| GitHub [template repositories](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-repository-from-a-template) | A starting point with its own history | A plain copy without updates is a good default |
| VS Code [profiles](https://code.visualstudio.com/docs/configure/profiles) | Exports settings, extensions and layout, without settings that belong to one machine | Decide per field what may leave. Local paths, accounts and permissions never do. |
| Node-RED [export](https://nodered.org/docs/user-guide/editor/workspace/import-export), [subflow properties](https://nodered.org/docs/user-guide/environment-variables) | Exports only the selected nodes. A subflow gets different values in each place. | Share one tool instead of a whole studio, and name what the receiver has to fill in |
| GitHub [reusable workflows](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows) | Declares inputs and secrets, and can be pinned to a commit | The same for shared factories. Secrets are named and never travel. |

## Experiments and evaluation

| Tool | What it does | For Lab |
| --- | --- | --- |
| Anthropic, [evaluating agents](https://www.anthropic.com/research/demystifying-evals-for-ai-agents) ✓ | Separates the transcript from the outcome, which is the final state. Also separates "succeeds at least once" from "succeeds every time". | Check the result, not the agent's words. Show all three trials. An unattended factory needs "every time". |
| Warp [benchmarks](https://docs.warp.dev/factories/benchmarks/) ✓ | Runs a worker, a stage or a whole task on fixed tasks, with repetitions. Tasks start from commits before the solution existed, and can be made from finished runs. | Very close to cases and experiments. Testing one stage alone is worth copying. Make sure the solution isn't in the history. |
| StrongDM [Software Factory](https://factory.strongdm.ai/) ✓ | Keeps scenarios outside the code, like a hidden test set, and builds copies of the outside services it depends on | Keep some cases away from the workers. Replace real services when a case would change something outside. |
| [Langfuse](https://langfuse.com/docs/evaluation/experiments/compare-experiments) | Compares experiments as a whole and case by case | Both views, starting with the cases that got worse |
| LangSmith [evaluation types](https://docs.langchain.com/langsmith/evaluation-types) ✓ | Compares two outputs side by side, and marks regressions and improvements against a baseline | "Which is better?" is easier than a score when taste matters. Allow a tie. |
| LangSmith [datasets](https://docs.langchain.com/langsmith/manage-datasets) ✓ | Every change makes a new version, and filtered traces can become examples | A case is a version in Git. Turning a rescued run into a case should take one step. Remove private data first. |
| MLflow [thresholds](https://mlflow.org/docs/latest/api_reference/_modules/mlflow/models/evaluation/validation.html) ✓ | Sets a fixed minimum and a minimum change against a baseline | "Better than before" and "good enough" are two questions |
| Argo Rollouts [analysis](https://argo-rollouts.readthedocs.io/en/release-1.3/features/analysis/) ✓ | A result can be successful, failed or inconclusive. Inconclusive pauses and waits for a person. | A third answer besides better and worse |
| Forkline [backtests](https://forkline.dev/docs/routines/testing-and-activity/) ✓, [announcement](https://forkline.dev/blog/forkline-routines/) | Replays up to 7 days of stored events to show how often a routine would have started. Duplicates and concurrency aren't simulated, and a test lists what it didn't check. | "Would it start?" is a different test from "does it work?". Always list what wasn't checked. |
| Pact [matrix](https://docs.pact.io/pact_broker/can_i_deploy) ✓ | Decides from the exact pairs of versions that were tested together | A result belongs to that factory version, those cases and that judge |

## Attention and supervision

| Tool | What it does | For Lab |
| --- | --- | --- |
| OpenAI [Symphony](https://openai.com/index/open-source-codex-orchestration-symphony/) ✓ | Reports that most people managed three to five sessions before switching became painful. The issue tracker became the control plane. | Work items and runs come first. Sessions are a detail you open when needed. |
| OpenAI [harness engineering](https://openai.com/index/harness-engineering/) ✓ | Describes the engineer's job as designing environments, stating intent and building feedback | Notes, checks and cases deserve a place as good as the conversation's |
| Linear [triage](https://linear.app/docs/triage) ✓ | An inbox for new issues, before they join the team's work | "Needs you" is separate from the list of everything |
| Linear [agents](https://linear.app/agents) ✓ | An issue can be given to an agent while a person stays the assignee | Every run has a person who is responsible for it |
| Warp [dashboard](https://docs.warp.dev/factories/factory-dashboard/) ✓ | A personal home page collects runs and items that wait for you, across factories | The same idea as Today |
| GitHub [agent sessions](https://docs.github.com/en/copilot/how-tos/copilot-on-github/use-copilot-agents/manage-and-track-agents) ✓ | One panel to follow, steer and stop sessions, with a log and token use | The basics for the Runs workspace. A decision that touches several runs needs more than a list of sessions. |
| HSE, [alarm management](https://www.hse.gov.uk/Humanfactors/topics/alarm-management.htm) ✓ | Every alarm should be relevant and have a defined response | If nobody has to do anything, it isn't in "Needs you". It's a comparison with industry, not a claim to follow its rules. |
| Grafana [alert grouping](https://grafana.com/docs/grafana/latest/alerting/fundamentals/notifications/group-alert-notifications/) ✓ | Combines related alerts into fewer notifications | Ask once when several runs wait for the same decision. Similar errors aren't the same decision. |
| Argo CD [metrics](https://argo-cd.readthedocs.io/en/latest/operator-manual/metrics/) ✓ | Being in sync and being healthy are two separate states | "Lab can't see it" isn't "it failed" |
| [Agent Flow](https://github.com/patoles/agent-flow), [Codex](https://community.openai.com/t/hierarchical-multi-agent-workflow-visual-tree-based-agent-orchestration-in-codex-app/1401395) and [Cursor](https://forum.cursor.com/t/hierarchical-ui-concurrency-view-for-multi-agent-workflows-in-agents-window/171765) users (summaries read on 24 December 2026) | One draws running agents as a live graph. The two requests ask for a tree of agents that folds, with a drawing as an option. | A tree first, and one map for both looks. See [0081](../decisions/0081-every-way-of-working.md#one-map-as-a-tool-of-its-own). |
| GitHub [Projects fields](https://docs.github.com/en/issues/planning-and-tracking-with-projects/learning-about-projects/about-projects) | Boards use their own fields, separate from open and closed | Don't guess an issue's stage. A finished run never moves a card by itself. |

## Trust and isolation

| Tool | What it does | For Lab |
| --- | --- | --- |
| [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) ✓, [content rules](https://apps.extensions.modelcontextprotocol.io/api/documents/csp-and-cors.html) | Interfaces run in a sandboxed frame, talk over messages and request extra permissions | The [model for Lab's tools](../stack.md#tools). A loaded image can also carry data out, so tools have no network. |
| VS Code [webviews](https://code.visualstudio.com/api/extension-guides/webview) | Views are isolated from the editor and limited in what they load | The frame and the code with access are different things |
| Figma [plugins](https://developers.figma.com/docs/plugins/how-plugins-run/) ✓ | Code that can read the document has no browser access. The interface has the browser, but not the document. They exchange messages. | A tool never holds both the data access and the network |
| VS Code [extension permissions](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security) ✓ | Extensions can do everything the editor can do | What Lab avoids for tools, and says openly about engines and connectors |
| VS Code [Workspace Trust](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust) ✓ | A new folder opens in a restricted mode, without running its code | Opening never runs anything. Trusting a folder isn't trusting a program. |
| Chrome [optional permissions](https://developer.chrome.com/docs/extensions/develop/concepts/declare-permissions) ✓ | An extension can ask for more access later, when it's needed | Ask when a tool gets a new command, not for everything at the start |
| Flatpak [portals](https://docs.flatpak.org/en/latest/basic-concepts.html) | The system lets you pick a file, and the app gets only that file | Let a tool ask for one file through Lab instead of a folder |
| [Wasmtime](https://docs.wasmtime.dev/security.html) ✓ | WebAssembly code reaches only the files it was given | An option for checkers from other people, if that need comes up |
| Node [permission model](https://nodejs.org/api/permissions.html) ✓ | Limits trusted code, and says that it doesn't stop malicious code | Not a sandbox. See the [test](earlier-design.md#a-child-process-can-read-its-neighbours). |
| [OpenCode permissions](https://opencode.ai/docs/permissions) ✓ | Rules allow, ask or deny per action and resource | The engine decides here, as [Lab's docs say](../stack.md#risks-to-check-early). Lab could show the active rules before a run. |
| OWASP, [excessive agency](https://genai.owasp.org/llm2026/llm032026-excessive-agency/) ✓ | Broad tools and permissions make a model's mistakes worse | Offer agents a few precise operations, never a general shell |
| MCP [security guidance](https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices) ✓ | Forbids passing on tokens that were meant for someone else | A connector uses its own credentials, and never the agent's or Lab's |
| MCP [HTTP transport](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) ✓ | Tells servers to check the `Origin` of every request and, when they run locally, to listen only on this machine | The same for [Lab's own API](../architecture.md#trust) and its MCP server |
| JupyterHub [security](https://jupyterhub.readthedocs.io/en/stable/explanation/websecurity.html) ✓ | The default setup isn't suitable for users who don't trust each other | Sharing one Lab between people needs its own design. One Lab per person is simpler. |

## Durable work

| Tool | What it does | For Lab |
| --- | --- | --- |
| OpenCode [command line](https://opencode.ai/docs/cli/) ✓, [web](https://opencode.ai/docs/cli/web) | One shared background server per user owns sessions, settings and tool execution. A private one is possible. | Other programs may be using that server, so Lab never stops one it didn't start |
| OpenCode [HTTP API](https://opencode.ai/docs/build/api) ✓ | Broad, and still marked experimental | One reason to use ACP. If Lab ever needs this API, pin the version. |
| VS Code [terminals](https://code.visualstudio.com/docs/terminal/advanced) ✓ | Reconnecting to a living process and starting it again with its old text are two features | Never show a restarted session as if it had continued |
| [Temporal](https://docs.temporal.io/encyclopedia/event-history) ✓ | Recovers a workflow by replaying its full history | Works because one system records everything. Lab does that for its own runs, and can't for outside systems. |
| Kubernetes [watch](https://kubernetes.io/docs/reference/using-api/api-concepts/) ✓ | Clients list, then follow changes from a position. If the position is too old, they get an error and list again. | The same for Lab's live events: snapshot, position, and start over when it has expired |
| [Server-sent events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events) | One-way updates over HTTP that reconnect by themselves | Lab's choice for live updates. Event IDs make it possible to continue. |
| [SQLite WAL](https://www.sqlite.org/wal.html) ✓ | One writer at a time, and all processes on the same computer | Never put Lab's database on a network drive |
| [W3C PROV](https://www.w3.org/TR/prov-dm/) | Describes a result by its inputs, the activity and who was responsible | The fields that evidence needs |
| [DVC stages](https://dvc.org/doc/user-guide/project-structure/dvcyaml-files) | A file says how to produce a result, separate from the result | Factory and evidence are separate in the same way |

## Factory definitions

| Tool | What it does | For Lab |
| --- | --- | --- |
| [Open Factory Spec](https://github.com/warpdotdev/open-factory-spec) ✓ ([overview](https://www.warp.dev/open-source/open-factory-spec)) | Stages, workers, automations, scorers and benchmarks as YAML and Markdown in Git | Lab [borrows from it](../factories.md#relation-to-other-formats). It keeps the benchmarks next to the factory. |
| Forkline [routine format](https://forkline.dev/docs/routines/spec/) ✓ | Rejects unknown fields and says exactly where the mistake is | The same in `lab check`. A typo must never be ignored. |
| Forkline [revisions](https://forkline.dev/docs/routines/) ✓ | Every change of the definition gets a number, and each run records the one it used. Old versions stay readable, also a secret that was pasted by mistake. | Runs pin a version. Warn about secrets in definitions, because Git keeps them too. |
| Forkline [command line](https://forkline.dev/docs/routines/cli-workflow/) ✓ | Finds the stored routine by name. Pushing a changed file updates it, also when it's already published. A dry run shows the plan first. | An equal name isn't proof of the same thing. Show what will change before writing. |
| Forkline [Foreman](https://forkline.dev/docs/routines/foreman/) ✓ | Sleeps while its workers run and wakes when one ends. Results that arrive together are given together. What a worker reports counts as information, not as instructions. It has no limit of its own on the number of workers. | A [foreman](../factories.md#foreman) delegates with its harness's own tools. Lab only shows it ([0081](../decisions/0081-every-way-of-working.md)). |
| Forkline [questions](https://forkline.dev/docs/routines/foreman/) ✓ | Each question is answered once. If it was replaced while you were typing, your text is kept and you're asked to check it. | Copy this for decisions in Lab, for two open windows as well as for a phone |
| GitHub [pull request events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#pull_request) ✓, Argo CD [automatic sync](https://argo-cd.readthedocs.io/en/latest/user-guide/auto_sync/) | Opening a pull request can start workflows. A change in a followed branch can be deployed. | Say this before Lab opens a pull request (V3). A draft can start things too. |
| GitLab [dependencies](https://docs.gitlab.com/user/project/merge_requests/dependencies/) ✓ | A merge request can be blocked until another is merged | Useful for changes in several repositories. Not every host has it, so don't promise the order. |

## UI layouts

| Tool | What it does | For Lab |
| --- | --- | --- |
| [Zed](https://zed.dev/features) ✓ | One tab can show editable parts of many files | A good way to review a change across files |
| [Figma toolbar](https://help.figma.com/hc/en-us/articles/360041064174-Access-design-tools-from-the-toolbar) | Tools are in one fixed place, and what you select decides what you can do | Show actions for the selected thing, not every action |
| [JupyterLab](https://jupyterlab.readthedocs.io/en/stable/user/interface.html) | A side panel, a main area with tabs and splits, and a panel with details | The familiar shape: navigation, work in the centre, details beside it |
| [Cursor canvases](https://cursor.com/blog/canvas) ✓ | An interactive view stays open beside the conversation | A result shouldn't disappear in a long conversation |
| [Warp dashboard](https://docs.warp.dev/factories/factory-dashboard/) ✓ | Separate pages for a factory's metrics, runs, workers and automations | A comparison for Runs and Factories. Lab starts with what needs you instead of metrics. |
| W3C [slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) | Defines keys, steps and spoken values | For any block with a movable value, such as a time range |

The earlier study compared four layouts for the same case. Its own findings are in [Pages](earlier-design.md#pages).

## Visual editors

Only relevant once a tool lets you edit by dragging, such as drawing a factory.

| Tool | What it does | For Lab |
| --- | --- | --- |
| Godot [3D handles](https://docs.godotengine.org/en/stable/classes/class_editornode3dgizmoplugin.html) ✓, [plugins](https://docs.godotengine.org/en/stable/classes/class_editorplugin.html), [undo](https://docs.godotengine.org/en/stable/classes/class_editorundoredomanager.html) | A drag has a starting value, and is confirmed or cancelled. Undo belongs to a scene. | One drag is one change in the YAML and one undo. Cancelling leaves nothing behind. |
| Unreal [tool manager](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/InteractiveToolsFramework/UInteractiveToolManager), [ways to end](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/InteractiveToolsFramework/EToolShutdownType), [input](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/InteractiveToolsFramework/UInputBehavior), [router](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/InteractiveToolsFramework/UInputRouter) | Ending a tool can mean complete, accept or cancel. A router decides who gets the mouse. | Switching workspace in the middle of a drag cancels it. It never accepts it. |
| Browser [pointer events](https://developer.mozilla.org/en-US/docs/Web/API/Pointer_events), [lost capture](https://developer.mozilla.org/en-US/docs/Web/API/Element/lostpointercapture_event) | A drag can be interrupted without a release | Treat an interrupted drag as cancelled |
| Houdini [handles](https://www.sidefx.com/docs/houdini/hom/state_handles.html), [events](https://www.sidefx.com/docs/houdini/hom/handle_events.html) | A handle is tied to a value directly, or through a calculation in both directions | Start with direct ties |
| Blender [gizmos](https://docs.blender.org/api/5.2/bpy.types.Gizmo.html), video editing ([5.1](https://docs.blender.org/manual/en/5.1/video_editing/edit/montage/editing.html), [5.2](https://docs.blender.org/manual/en/5.2/video_editing/edit/montage/editing.html)) | Ready-made controls, and snapping to useful points | Offer ready controls before custom ones |
| Unity [disc](https://docs.unity3d.com/6000.0/Documentation/ScriptReference/Handles.Disc.html), [nearest control](https://docs.unity3d.com/6000.0/Documentation/ScriptReference/HandleUtility.AddControl.html) | The closest control gets the click | The editor decides between overlapping items, not the extension |
| Figma widgets, [state](https://developers.figma.com/docs/widgets/widget-state/) and [undo](https://developers.figma.com/docs/widgets/undo-redo/) | Shared state is separate from the rest, and each user has their own undo | Choose on purpose what is shared |
| xterm.js [terminal](https://xtermjs.org/docs/api/terminal/classes/terminal/), [options](https://xtermjs.org/docs/api/terminal/interfaces/iterminaloptions/) | Input and size go to the process. Input can be switched off in the view. | A terminal has no undo. The process has to refuse a second writer, because a disabled field isn't enough. |

## Shared formats

| Tool | What it does | For Lab |
| --- | --- | --- |
| Kubernetes [names](https://kubernetes.io/docs/concepts/overview/working-with-objects/names/), Backstage [references](https://backstage.io/docs/features/software-catalog/references/) | Something is identified by its kind, its scope and its name. A deleted and recreated object isn't the same one. | The basis for `connection + kind + id`. Prefer IDs that are never reused. |
| [WIT packages](https://component-model.bytecodealliance.org/design/wit.html) | Interfaces have a name and a version, separate from any program | A kind can outlive the extension that invented it |
| [JSON Schema IDs](https://json-schema.org/understanding-json-schema/structuring) | An identifier looks like an address, but doesn't have to be downloaded | Opening saved work must not need the network |
| MCP registry [names](https://modelcontextprotocol.io/registry/authentication), [sub-registries](https://blog.modelcontextprotocol.io/posts/2025-09-08-mcp-registry-preview/) | Publishers prove who they are, and others can make their own selection | A team can recommend extensions without a central approval |
| [OpenTelemetry schemas](https://opentelemetry.io/docs/specs/otel/schemas/) ✓ | Describe how to transform data from one version to the next | A new version of a kind should say how to read the old one |
| [Semantic Versioning](https://semver.org/), MCP [initialization](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle) | A breaking change gets a new major version. Both sides agree on a version and on features when they connect. | Ask a connector or an engine what it supports. Don't work it out from its version. |
| [Gateway API conformance](https://gateway-api.sigs.k8s.io/docs/conformance/) ✓ | Separates core features from extended ones, with tests for both | Say which parts an engine supports instead of "compatible" |
| [RFC 6410](https://www.rfc-editor.org/rfc/rfc6410.html#section-2.2) | An Internet standard needs independent implementations that work together | Two tools by one author don't prove a format |
| [OpenTimelineIO](https://opentimelineio.readthedocs.io/en/latest/tutorials/feature-matrix.html), its [ranges](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html) and [time](https://opentimelineio.readthedocs.io/en/latest/api/python/opentimelineio.opentime.html) | Support differs per feature and direction. It distinguishes ends that are included and ends that aren't. | For each importer, list what gets lost. Write down units and whether the end counts. |
| [W3C annotations](https://www.w3.org/TR/annotation-model/#states) | A note points to a part of something and to the version it was written for | How a note should point to code, so Lab can tell when it's outdated |

## Different machines

| Tool | What it does | For Lab |
| --- | --- | --- |
| [Terraform lock file](https://developer.hashicorp.com/terraform/language/files/dependency-lock) ✓, [checksums](https://developer.hashicorp.com/terraform/cli/commands/providers/lock) | Separates "which versions are allowed" from "which one was chosen", with checksums per platform | An extension is pinned to exact content. A checksum doesn't say that the author can be trusted. |
| Terraform [replacing a provider](https://developer.hashicorp.com/terraform/cli/commands/state/replace-provider) | Moving things to another provider is an explicit command with a backup | Replacing a connector never moves existing references silently |
| [uv tools](https://docs.astral.sh/uv/guides/tools/), [Cargo](https://doc.rust-lang.org/cargo/reference/resolver.html) | Each tool has its own dependencies. Two versions cause trouble only where they exchange types. | Extensions don't share libraries. They share plain data. |
| VS Code [platform packages](https://code.visualstudio.com/api/working-with-extensions/publishing-extension) | One extension can have a package per platform | Needed for connectors that are compiled programs |
| [FFmpeg](https://ffmpeg.org/ffmpeg.html) ([codecs](https://ffmpeg.org/ffmpeg-codecs.html)) | Lists what it was built with | A list isn't proof. See the [test](earlier-design.md#a-listed-feature-can-fail). |
| macOS: [Homebrew](https://docs.brew.sh/Installation), [file access](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox) | The install folder depends on the processor. Sandboxed apps reach only the files a user chose. | A program found in the terminal may be missing when Lab starts from an icon. Check when macOS comes. |
| Linux: [Flatpak](https://docs.flatpak.org/en/latest/sandbox-permissions.html) | A packaged app sees only part of the system | One reason to ship Lab as a plain file |
| Windows: [App Paths](https://learn.microsoft.com/en-us/windows/win32/shell/app-registration), [CreateProcessW](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw), [WSL files](https://learn.microsoft.com/en-us/windows/wsl/filesystems) | Programs are found in other ways, and WSL has its own files and processes | Not planned. Treat WSL as a separate machine. |
| Python [subprocess](https://docs.python.org/3/library/subprocess.html) | Documents how starting programs differs per system | Pass a program and its arguments as a list, never as one line of shell |
| Tauri [sidecar](https://v2.tauri.app/develop/sidecar/) | Ships another program inside a desktop app | How a desktop app could include Lab's binary. Closing the app must not stop the work. |
