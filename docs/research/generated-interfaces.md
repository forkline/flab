# Interfaces that an agent makes

Read on 24 December 2026 · Led to [0028](../decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text) and [Blocks in answers](../blocks-in-answers.md) · Tested in [61](../experiments/0061-can-models-write-blocks.md)

## What it means for Lab

- **There are two ways:** the agent fills in parts of a fixed set, or it writes a free page that runs in a sandbox. Lab does the first in answers, and the second later as "Open as a page".
- **A piece of the answer is the only way that works with every engine today.** ACP has nothing for interfaces. OpenCode names an MCP App in a result only behind an experimental flag, and can't be asked for the page over ACP.
- **OpenCode went the same way.** Its desktop app draws a fenced `ui` block. The tool call that it tried before was dropped together with the app that had it.
- **In a chat, a press can become the person's next message:** so in A2UI, MCP Apps and Claude's visuals. In Lab you see the words first and send them.
- **We don't take a format from outside.** Each brings its own state, actions and nested parts. We take three ideas: a set of parts that is checked, one text for the model made from that set, and showing what can't be drawn as it was written.
- **A model has to be told, and that costs tokens.** OpenCode's block has an open issue because no agent is told about it.

## Side by side

| | Who writes what | While it arrives | A press | How it's kept apart |
| --- | --- | --- | --- | --- |
| **A2UI 1.0** | The agent sends JSON messages with parts of a catalog that the app has | Message by message | An `action` event with a name, and if wanted a readable `userMessage` | No code from the agent |
| **OpenUI** | The model writes a line language of its own, made for a library of components | Line by line | An action that the app handles, such as the next message | No code from the model |
| **json-render** | JSON checked against a catalog in Zod | As JSON patches, one a line | Named actions, with a handler in the app | No code from the model |
| **Vercel AI SDK** | A developer writes the components. The result of a tool is shown with the one that belongs to it. | States of the tool call: input there, output there, failed | Whatever the component does | Not needed: the code is the app's |
| **MCP Apps** | The author of an MCP server delivers a page in HTML | The page itself | A message to the chat, new context for the model, or a tool call | A frame with a sandbox, no network unless declared |
| **OpenCode's `ui` block** | The model writes an indented outline | By whole lines | Nothing, it is only for looking | No code from the model |
| **Claude's visuals in a chat** | The model writes HTML | While it is written | A follow-up message | Not read |
| **ChatGPT's Intelligent UI** | The model writes Markdown, JSX with OpenAI's own components, and JavaScript | A compiler on the server closes what is still open | Code in the answer reacts at once. How it reaches the model isn't explained. | A sandbox, a small interface to the app, no network |

**AG-UI isn't one of them.** It is the protocol between an agent and an app that carries such interfaces, and says so itself.

| | Licence | How far |
| --- | --- | --- |
| [A2UI](https://github.com/a2ui-project/a2ui) | Apache-2.0 | 1.0 since this year, begun by Google. Renderers for React, Angular, Lit, Flutter and SwiftUI. About 20,400 stars. |
| [OpenUI](https://github.com/thesysdev/openui) | MIT | Before 1.0. About 25,300 stars. |
| [json-render](https://github.com/vercel-labs/json-render) | Apache-2.0 | 0.24.0 of 9 December 2026, with a renderer for Svelte 5. About 20,200 stars. |
| [AI SDK](https://github.com/vercel/ai) | Apache-2.0 | Not looked at |
| [MCP Apps](https://github.com/modelcontextprotocol/ext-apps) | From MIT to Apache-2.0 | Specification of 26 January 2026, library 2.2.0 of 16 December 2026 |
| [AG-UI](https://github.com/ag-ui-protocol/ag-ui) | MIT | About 23,900 stars |

Sources: [A2UI 1.0](https://a2ui.org/specification/v1.0-a2ui/) and [Google's announcement](https://developers.googleblog.com/en/a2ui-10-build-delightful-fast-reliable-agentic-experiences/) · the READMEs of the repositories above · [generative interfaces in the AI SDK](https://ai-sdk.dev/docs/ai-sdk-ui/generative-user-interfaces) · [MCP Apps, specification](https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx) and [which apps support it](https://modelcontextprotocol.io/extensions/client-matrix) · [AG-UI about generated interfaces](https://docs.ag-ui.com/concepts/generative-ui-specs)

## OpenCode

Read in the source of 2.6.6, commit `bd15a6c2`. We didn't run it.

- **The `ui` block** of the desktop app has rows, columns, boxes, buttons, fields and more, up to 120 lines and four frames deep. The buttons do nothing. That agents aren't told about it is [issue 73377](https://github.com/anomalyco/opencode/issues/73377), open.
- **The tool before it,** `genui_render` ([54747](https://github.com/anomalyco/opencode/pull/54747)), used a language like OpenUI's, checked each call and had a setting to switch it off. It reached only a test version. The app that it was for was removed, and the issue was closed ([68951](https://github.com/anomalyco/opencode/issues/68951)).
- **Refused:** a typed block with a sandbox for HTML ([62258](https://github.com/anomalyco/opencode/issues/62258), "not something we plan to build"), and A2UI ([63407](https://github.com/anomalyco/opencode/issues/63407), [50306](https://github.com/anomalyco/opencode/issues/50306)).

**What of an MCP server's result comes over ACP:**

| | |
| --- | --- |
| Text and pictures | Yes |
| `structuredContent` | No ([64837](https://github.com/anomalyco/opencode/issues/64837), open) |
| `ui://`, the address of an MCP App | Only with the flag `experimental.mcp_apps`, which is off in releases. Then a result has the server, the address and the structured content in `rawOutput.metadata.mcpApp`. In code mode it is one level deeper, under each call. |
| The page behind that address | No. Reading it and calling back exist in OpenCode's own API, not over ACP. |
| The `instructions` of the server | They become part of the model's instructions |

**Its `question` tool does come over ACP,** as a form, if the client says that it can show one. It refuses fields that look like secrets.

## ACP

- An answer is made of text, images, sound and files. Clients should show text as [Markdown](https://agentclientprotocol.com/protocol/content). Kinds of one's own begin with `_`.
- We found nothing for MCP Apps or generated interfaces, also not among the proposals.
- A question to the person ([elicitation](acp.md)) is stable, and so is `systemPrompt` since 6 November 2026, with which a client adds to an engine's instructions. OpenCode 2.6.6 doesn't offer it.

Source: [agentclientprotocol.com](https://agentclientprotocol.com/)

## What the chat products say

- **OpenAI** [writes](https://openai.com/index/how-we-built-intelligent-ui/) that inline HTML was slow to write and sometimes crashed the app on phones, that prepared cards couldn't adapt to small changes of a request, and that simple questions may need only text. You can choose "Simple" under [Visual answers](https://help.openai.com/en/articles/20001598-intelligent-ui-in-chatgpt), and some visuals may still appear.
- **Claude's** [visuals](https://support.claude.com/en/articles/13979539) are a beta for the web and the desktop, not for phones. They are gone unless you keep one as an artifact or a file.

**For Lab:** both let you keep to text. Prepared parts have the limit that OpenAI names. That is why "Open as a page" is planned, and not left out.

## How large the formats are

OpenUI's [own benchmark](https://github.com/thesysdev/openui/tree/main/benchmarks) over seven examples: 4,800 tokens in its language, 9,122 in YAML, 10,180 as json-render's patches. Those are nested pages, converted from its own output, so it isn't a comparison for flat blocks. In our trial, YAML was about a fifth smaller than JSON, and read a half-written block as a complete one.

## Foremen on Forkline

- A foreman's instructions are the `prompt` of its routine. Workers don't see it, so what is said there costs only the foreman.
- With `askOwner: true` it has a tool to ask you, `ask_owner`. The question is plain text with suggested answers.

Source: [Foreman routines](https://forkline.dev/docs/routines/foreman)

## Not read, or not sure

- OpenAI's two pages were read as summaries, not word by word. Nothing says what copying or exporting such an answer gives.
- How Claude isolates its visuals, and the source of any chat product.
- Stars, versions and flags are those of the day above. A2UI's and OpenUI's renderers weren't tried.
- OpenCode's pull request says that installing a package of OpenUI sends usage data. We didn't check that.
