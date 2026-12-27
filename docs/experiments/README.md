# Experiments

What we tried, what happened and how to repeat it. Failed and cancelled ones are here too, so nobody has to repeat them by accident.

| # | Question | Answer |
| --- | --- | --- |
| 1 | [Does work survive when an engine is interrupted?](0001-interrupting-an-engine.md) | Only if the process holding the agent survives |
| 2 | [Can a stuck tool freeze the others?](0002-frames-that-freeze.md) | Yes, unless every tool has a host of its own |
| 3 | [Are isolated frames fast enough, and do they really have no network?](0003-frames-speed-and-network.md) | Fast enough. Closing the network needs one more header. |
| 4 | [Does an engine stay inside its working copy?](0004-writes-outside-the-copy.md) | No. OpenCode's shell doesn't ask. |
| 5 | [Which kind of Git copy leaves your repository alone?](0005-private-git-copy.md) | A bare shared clone with its own worktree |
| 6 | [Could Lab sandbox an engine with bubblewrap?](0006-bubblewrap-sandbox.md) | Cancelled. It works, with many exceptions. |
| 7 | [Is the record honest when the runner is stopped at any moment?](0007-stopping-the-runner.md) | Yes, 120 times. Don't repeat it on your machine. |
| 8 | [Does the factory checker survive broken files?](0008-corrupted-factory-files.md) | Yes, 3,000 of them |
| 9 | [Does a real model work over ACP?](0009-real-model-over-acp.md) | Yes. Its cost can be missing. |
| 10 | [Which interface style suits Lab?](0010-interface-styles.md) | A layout for each workspace, and one theme |
| 11 | [What does it cost to sync the record?](0011-syncing-the-record.md) | About 70 ms per run for the events that matter |
| 12 | [Are blocks fast enough, also with a lot of data?](0012-blocks-speed.md) | Yes, once the library stopped doing work while loading |
| 13 | [What protects a tool in Firefox?](0013-tools-in-firefox.md) | Its own process, but host names and WebRTC get out |
| 14 | [What does OpenCode do with an MCP server that Lab gives it?](0014-lab-as-an-mcp-server.md) | It uses it, forgets it with the session, and cuts long results |
| 15 | [Which library can read a date out of a sentence?](0015-dates-from-one-line.md) | None without guessing, so Lab has a small parser |
| 16 | [How far is the page behind a real run?](0016-real-runs-in-the-page.md) | About a tenth of a second |
| 17 | [What can build a tool inside one Rust program, and how fast is a save on the screen?](0017-building-typescript-in-rust.md) | rolldown, for 20 MB. A save shows after a fifth of a second. |
| 18 | [What happens when Lab changes itself?](0018-first-real-task.md) | It works, but someone has to read the result. In all three runs, the checks and the reviews let a real mistake through. |
| 19 | [How fast do tools hear from each other, and what do many shared things cost?](0019-tools-together.md) | A tenth of a second. 1,000 things cost nearly nothing, 5,000 are noticeable. |
| 20 | [Does a tool's command end when nobody waits for it any more?](0020-ending-a-command-with-its-request.md) | Yes, within 60 ms, also when the page or `lab serve` ends. What the command started itself can go on. |
| 21 | [What does a panel cost with many runs, and how often does it ask?](0021-what-a-panel-costs.md) | About 20 ms with 1,000 runs and 105 ms with 5,000, nearly all of it the look at the folders. At most once a second for each question. |
| 22 | [What does it take to change a tool by hand in the page?](0022-changing-tools-by-hand.md) | A new preview after 0.4 s, most of it the wait for the next key. A change with its commit takes 40 ms. Comments stay. |
| 23 | [What does Lab add when an agent makes a tool, and how soon do lines arrive?](0023-asking-an-agent-for-a-tool.md) | About 0.4 s around the agent's work. A line arrives after 0.5 ms, and a silent command ends 22 ms after "stop". A real model got 6 of 8 requests right, and all 8 after we changed one rule. |
| 24 | [Is a long conversation smooth in an isolated frame?](0024-a-long-conversation-in-its-frame.md) | Yes, also with 5,000 messages. With a slow CPU, scrolling fast had up to 10% late frames, and 5% was the limit. A screen reader needs a switch. |
| 25 | [What does a conversation need from OpenCode and Git?](0025-what-a-conversation-needs.md) | Half a gigabyte while it waits, and under a second to come back. Uncommitted files can be copied without touching the checkout. |
| 26 | [What does OpenCode tell a client about its subagents?](0026-what-opencode-says-about-subagents.md) | Everything, if the client asks with OpenCode's own option. Without it, Lab takes a subagent's words for the agent's, and the end of the turn for the end of the work. |
| 27 | [How fast is a board with many cards?](0027-a-board-with-many-cards.md) | One picture later, also with 5,000, because it draws at most 100 in a column. |
| 28 | [What happens to a message, a request and "Stop" while agents work?](0028-writing-while-agents-work.md) | If the main agent goes on by itself, a message makes OpenCode leave out its words, so Lab waits. Deleting a session deletes those below it. |
| 31 | [How soon does the text of a conversation arrive, and what does a long one cost?](0031-following-a-conversation.md) | After 13 ms, and 25 ms for the slowest 5%. The last page of 5,000 entries takes 2 ms. The page doesn't grow. The core kept 51 MB more, and 30 MB was the limit. |
| 35 | [How many requests does a board need on Forgejo?](0035-what-a-board-costs-on-forgejo.md) | 51 for 50 tickets, and two more for each open pull request. So Lab asks every five minutes, and reads the pull requests of the first 100. |
| 40 | [Is the real conversation tool smooth on a slow computer?](0040-the-conversation-tool-on-a-slow-computer.md) | Not reliably. From the end it usually is, from the middle often not: 3 to 25% late frames, with a limit of 5%. |
| 42 | [How long does a search take in 1,000 conversations?](0042-searching-1000-conversations.md) | 40 to 45 ms with 100 entries each, and the limit was 100 ms. Making the index again takes 10 s. |
| 45 | [How soon is Today there, with a lot of work?](0045-how-soon-today-is-there.md) | After 0.5 s with 1,000 work items and 500 runs, and the limit was 1 s. "Needs you" takes 0.4 s. |
| 50 | [Can Lab run connectors in TypeScript itself?](0050-connectors-in-typescript.md) | Yes, with QuickJS-NG for 4 MB. WebAssembly is as fast to start and as well contained, but Lab grows by 17 to 19 MB. Both get built, TypeScript first ([0072](../decisions/0072-what-an-extension-is-made-of.md)). |
| 51 | [Which help lets an extension use more of npm?](0051-npm-packages-in-extensions.md) | 41 of 70 packages work in QuickJS today, 59 with help: `Buffer`, `process`, web streams, `Request`, `crypto` and some of Node. A few things are wrong without a word and have to be fixed. |
| 52 | [How much of npm works with the parts of Node in the engine?](0052-parts-of-node-in-the-engine.md) | 55 of 70 packages, none of them wrong without a word, and an extension that uses none of it starts as before. 20 of 30 clients is the least that experiment 51's mark allows. |
| 53 | [What do components in Wasmtime cost in Lab?](0053-components-in-wasmtime.md) | A small one takes a tenth of a second, nearly all of it compiling, so there is no cache. Lab grows by 13 MB. |
| 55 | [Are Runs and Factories there at once, and does typing keep up?](0055-runs-and-factories.md) | Yes: under 0.3 s with 500 runs and 50 factories, a key shows within 18 ms, and a mistake after 0.2 s. |
| 56 | [Does OpenCode's first turn always have Lab's server?](0056-does-the-first-turn-have-labs-server.md) | No. If OpenCode is slow to start and Lab's server takes more than 2 s, the turn begins without its instructions and operations. So the runner waits until OpenCode has listed them, at most 15 s. |
| 57 | [Does the map of agents stay calm when 30 agents report at once?](0057-does-the-map-stay-calm.md) | Yes: at 300 reports a second a click and a key show within 30 ms, and the page never stops for 50 ms. |
| 59 | [Can Lab find the id of work that an agent started elsewhere?](0059-can-lab-find-the-id-of-work-started-elsewhere.md) | Not reliably from what OpenCode reports: by default the model decides what comes back. The MCP server is told which agent calls. |
| 60 | [Does who wrote last say whose turn it is?](0060-who-wrote-last.md) | Not reliably: at least 4 of 13 issues from outside land in the wrong column. |
| 61 | [Can models write blocks for an answer, and in YAML or JSON?](0061-can-models-write-blocks.md) | Yes: 26 of 26 were right, and text stayed text. JSON, because a slip or a half of it is never a wrong value. |
| 62 | [With a real engine, do models write blocks where they help, and only there?](0062-do-real-models-write-blocks.md) | Yes: none in 24 conversations for text, and 7 of 7 right with the few lines, which now cost about 140 tokens a request. |
| 63 | [Does the Forkline connection work with the real Forkline?](0063-the-first-look-at-a-real-forkline.md) | Reading does, after fixes: stopped runners showed as agents, and the map could open out of sight. No foreman run to try. |
| 64 | [Can Claude Code be an engine in Lab?](0064-can-claude-code-be-an-engine.md) | Yes, over its SDK's adapter today without a change of Lab, and over its own stream of JSON with an adapter to build. Sign-in decides which. |
| 65 | [Can a panel move without loading its tool again?](0065-moving-a-frame.md) | Yes, if only CSS moves it. In the tree of the page, Svelte's way of moving loads the frame again. |
| 66 | [Does the prompt of a first conversation get one small result, with real models?](0066-the-first-conversation.md) | Mostly: it asked once with real choices after 15 to 29 seconds and stayed in the copy. One of four times with a question tool, the three sentences before the question were missing. |
| 67 | [Does Lab's adapter work with a real Claude Code?](0067-the-adapter-with-a-real-claude-code.md) | Yes. A command in the background outlives the turn and Stop, and `EnterWorktree` leads out of the conversation's folder. |
| 68 | [Does a pull request say that Claude made it?](0068-what-a-claude-pull-request-says.md) | Often by one sign only. Of 50 with a link to a session, 12 had a `claude/` branch. Of 50 such branches, 2 had the link in the text and 32 in the newest commit. |
| 69 | [What do composed messages, `/name` with cards, `blocked_path` and `/clear` do in a real Claude Code?](0069-who-can-start-something-in-claude-code.md) | Composed messages start nothing. `blocked_path` is where a link leads. `/clear` begins a session that the next start forgets, so Lab doesn't pass it on. |
| 70 | [What does a program hear that takes the port of a page that is still open?](0070-a-stranger-on-labs-port.md) | More than the page means to send: browsers keep connections and repeat requests. So the page never sends its key. |
| 71 | [Do real models keep the notes of a goal, and what gets into them?](0071-do-real-models-keep-the-notes-of-a-goal.md) | Only after Lab's words to the model said when to write. Then a second conversation used a decision from them, and a harmless planted line of a ticket became a rule in them. With words about who asked, it was noted as the ticket's, once. |
| 72 | [Where does a press go right after a tool appears?](0072-presses-before-a-tool-is-drawn.md) | To what the browser drew last, so for about 35 ms to Lab's page. A person sees the tool in the moment in which it can be pressed. Only a test can be faster. |
| 73 | [Why did a test say that Lab isn't answering?](0073-a-test-that-outlives-its-time.md) | It most likely didn't stop. A synchronous call holds back the time limit of a test, and the picture of the page is taken after Lab was stopped. |
| 74 | [Does a real model read a note that is only in the list, and does it say what to keep?](0074-do-real-models-read-and-suggest-product-notes.md) | It read the right one, 5 of 5 times. It said what the person had decided only after Lab's words asked for that before the end, 1 of 1 time, and not with two weaker wordings. |
| 75 | [Does a small model write a block with a `query`, and only where it helps?](0075-do-real-models-use-a-query-in-a-block.md) | Only once the few lines said that nothing has to be read first: before that, 2 of 3 tasks about work in Lab got no block. No `query` where the numbers were given. |
| 77 | [Is the real conversation tool smooth with a long conversation?](0077-the-real-conversation-tool-with-a-long-conversation.md) | On a normal computer yes, with up to 5,000 messages. With a slow CPU, late frames from the middle are 5 to 14% with 1,000 and about half with 5,000. |
| 78 | [Can one static `flab` with musl serve every Linux?](0078-flab-linked-statically-with-musl.md) | Not yet. It builds, and four tests of the lock of an extension fail, because musl ends a process in a way that the lock refuses. |
| 79 | [Does a real agent make a tool when somebody asks for one in a conversation?](0079-does-a-real-agent-make-a-tool-in-a-conversation.md) | Yes, 11 of 11 times with Claude Sonnet and without a correction, once two operations and a guide were there. Whether it looks like what was asked for depended on a few sentences of the guide. |
| 80 | [Can OpenCode make a panel from a conversation, and does a follow-up change it?](0080-can-opencode-make-a-panel-from-a-conversation.md) | Yes, and not reliably with the one real model that we tried: 3 of 9 panels worked. With one press that sends a preview's error to the agent, and one more sentence in the guide, 4 of 6 later: three at once, one after the press. Its free models stopped at a usage limit. With Claude, two follow-ups changed the panel. |
| 81 | [Can Flab be a desktop app with Tauri?](0081-can-flab-be-a-desktop-app-with-tauri.md) | Yes, as a second program that is only a window. With a few settings a tool can send nothing out, but a looping tool freezes the whole page, and the process that runs it has no sandbox unless the app switches it on. |
| 82 | [Does the window hold with Chromium, Tauri 3 and CEF?](0082-does-the-window-hold-with-chromium.md) | Yes: a tool is isolated as in Chromium with no settings, and WebKit's faults don't appear. It is 157 MB to download, needs a release of Flab for each security fix of Chromium, and is still alpha. So: WebKit now, CEF when it is stable. |
| 83 | [Is a tool contained in Flab's window, as built?](0083-is-a-tool-contained-in-flabs-window.md) | Yes: nothing left the computer, nothing of Tauri could be reached, and without WebKit's sandbox there is no window. The sandbox had the person's whole cache folder in it at first, and WebKit alone doesn't notice every page that hangs. Both are fixed. |
| 84 | [What did the browser tests find in WebKit?](0084-what-the-tests-found-in-webkit.md) | Mostly the notice about the browser, and some faults of the page, now fixed. Open: WebKit can send a pass to a stranger that kept a connection, and a tool in a loop can take all the memory. |

The prototypes from before this repository are in [The earlier design](../research/earlier-design.md).

## Adding one

Use the next number and these headings: **Question**, **Setup** (versions included), **Result**, **What follows**, **Repeat it**. Say what you didn't test. Read [AGENTS.md](../../AGENTS.md) first: an experiment never stops a process it didn't start.
