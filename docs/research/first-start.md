# First starts, tours and onboarding by conversation

Read on 25 December 2026 · For [step 20](../plans/wave-5-living-in-it.md#step-20-first-start) · Led to [0102](../decisions/0102-first-start-without-a-tour.md)

## What it means for Lab

- **No tour over the page.** Explanations that come before anyone needs them are skipped and forgotten. Put the words where the thing is missing, with the one button that fills it.
- **What needs no model comes without one,** and fits on one page: an engine, a folder, Git's name for you.
- **The conversation is offered, not started.** It costs tokens, it can be wrong, and help that people start themselves is finished more often than help that starts itself.
- **The first result comes from their own repository,** and is small: something read and explained, then one change that they can throw away.
- **Ask only what changes what happens next,** with choices from what was found rather than an empty field. No question about a role.
- **Nobody should have to finish anything.** Checklists mostly aren't finished.
- **Few of the numbers below carry over.** They are from phone apps, games and web services for companies. We found no measurement of a first start of a tool for developers, or of onboarding by conversation. So [watching people](../plans/wave-5-living-in-it.md#step-20-first-start) is the test.

## Patterns

How good a source is: **measured** (a study with a method), **vendor numbers** (from a company that sells the thing, method not shown), **advice** (experts, no new measurement).

| Pattern | Verdict | What is known | Source |
| --- | --- | --- | --- |
| Cards or slides before the start | **Avoid** | 70 people, four phone apps: success 91% with and 94% without, no real difference. Those who read it found the tasks harder (4.9 against 5.5 of 7). | [NN/g 2020](https://www.nngroup.com/articles/mobile-tutorials/), measured, small |
| Step-by-step tour with tooltips | **Avoid** | Help that is pushed is skipped, forgotten and doesn't make tasks better. In one vendor's 15 million interactions, tours that people start themselves are completed far more often (+123%), and each further step loses people. | [NN/g 2023](https://www.nngroup.com/articles/onboarding-tutorials/), advice · [Chameleon](https://www.chameleon.io/blog/product-tour-benchmarks-highlights), vendor numbers, undated |
| Tutorial for something new and complex | **Depends** | In three games with 45,000 players, tutorials raised play time by up to 29% in the most complex one and did nothing significant in the two simpler ones. | [Andersen et al., CHI 2012](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/), measured, games |
| Contextual hints | **Use** | Shown when there is a sign that they're needed, easy to close and to find again. | [NN/g 2023](https://www.nngroup.com/articles/onboarding-tutorials/), advice |
| Empty places that teach | **Use** | Say what the state is, what belongs here, and give a direct way to fill it. Never "nothing here" while it's still loading. | [NN/g 2021](https://www.nngroup.com/articles/empty-state-interface-design/), advice |
| Learning by doing | **Use** | People start using software at once and don't read first. | [Carroll and Rosson 1987, as NN/g sums it up](https://www.nngroup.com/articles/paradox-of-the-active-user/), measured, old |
| Progressive disclosure, fewer things at first | **Use** | A word processor with the risky functions switched off: 21% to 26% faster early on in two studies, and more facts learned. | [Training wheels, as NN/g sums it up](https://www.nngroup.com/articles/training-wheels-user-interface/), measured, 1984, read only in a summary |
| Checklist "first steps" | **Depends** | 188 companies: completion 19.2% on average, 10.1% in the middle. Tours started from a checklist are completed 21% more often. A list is a place to come back to, not a path that people walk. | [Userpilot 2024](https://userpilot.com/blog/?p=197841) and Chameleon, vendor numbers |
| Sample data or a demo project | **Depends** | Gives something to look at before there is own data. Known failures are samples that stay mixed with real things. Only for someone with nothing of their own, marked, and removed in one press. | [NN/g 2021](https://www.nngroup.com/articles/empty-state-interface-design/), advice. We found no study. |
| Ask for the goal or role first | **Depends** | One company saw its setup completed less often with a use-case question (no numbers). Notion picks templates from such an answer. So: only if the answer changes something that the person sees. | [Rows](https://rows.com/blog/post/experimenting-with-questions-and-hints-in-the-user-onboarding), vendor, read only in a summary |
| Time to first value as the measure | **Use** | A completed tour says little: it can be completed and nothing changes. Count the first real result. | Advice from vendors |
| Skip, leave and come back | **Use** | Home Assistant goes on where you stopped. VS Code and Zed open their welcome again from the commands. | [Home Assistant](https://www.home-assistant.io/getting-started/onboarding/), [Zed](https://zed.dev/docs/getting-started), their docs |
| Videos | **Avoid** inside Lab | 6.9 million viewings of course videos: people watch at most about 6 minutes. Nothing about software help. A video also goes stale with each change. | [Guo et al. 2014](https://up.csail.mit.edu/other-pubs/las2014-pguo-engagement.pdf), measured, courses |
| Onboarding as a conversation | **Depends** | A field that asks for free text makes people find words for what they want: the "articulation barrier". In a health study with 206 people, a chatbot was liked better than a form and took longer. A wrong setup that looks convincing is harder to spot than an empty one. | [NN/g 2023](https://www.nngroup.com/articles/ai-articulation-barrier/), advice, from image prompts · [Soni et al. 2022](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC9606606/), measured, read only in a summary · [UI-Patterns 2026](https://ui-patterns.com/blog/onboarding-is-becoming-a-conversation), advice |
| Pages that a model generates for each person | **Avoid** for a first start | Raters liked them, in tests that left out speed. A result can take a minute or more, and can be wrong. It also isn't the same twice, so nobody can help with it or test it. | [Google 2025](https://research.google/blog/generative-ui-a-rich-custom-visual-interactive-user-experience-for-any-prompt/), measured by its maker |

## What others do

Their documentation, unless said otherwise. We ran none of them for this page.

| Tool | The first minutes | Brought back later | Take |
| --- | --- | --- | --- |
| [Claude Code](https://code.claude.com/docs/en/quickstart) | Sign-in on first use, then an empty prompt. The docs suggest "what does this project do?" and `/init`. | `/help`, `/powerup` (short lessons), `/doctor`, `/team-onboarding` for a colleague ([commands](https://code.claude.com/docs/en/commands)) | Start by reading, not changing. A checkup that can be run at any time. |
| [Codex app](https://developers.openai.com/codex/quickstart) | Sign in, choose a chat, a project or a folder, write | Not read | Choosing where comes before writing |
| [OpenCode](https://opencode.ai/docs/) | Install, `/connect` a provider, write | `/connect` again | The sign-in stays with the engine |
| [VS Code](https://code.visualstudio.com/api/ux-guidelines/walkthroughs) | Walkthroughs: a checklist with an action for each step | Stays, and [ticks itself](https://code.visualstudio.com/api/references/contribution-points) when a command ran or a setting changed. Its advice: few steps, few walkthroughs. | Tick from what happened |
| [Zed](https://zed.dev/docs/getting-started) | A welcome page with "open a folder" and "clone" while nothing is open | The command "Welcome" | An empty state instead of a wizard |
| [Warp](https://docs.warp.dev/getting-started/quickstart-guide) | An account is optional, and its agent needs one | Not read | Don't make a sign-in the door to everything |
| [Home Assistant](https://www.home-assistant.io/getting-started/onboarding/) | Account, location, what it found on the network. Restoring a backup is on the first screen. | What was found can be set up later | Look for things itself. The second path is visible at once. |
| [Tailscale](https://tailscale.com/kb/1017/install) | Sign in, then a page that waits for the second device. A colleague is invited and joins what is there. | Admin console | Wait for the real event and show it |
| [GitHub CLI](https://cli.github.com/manual/gh_auth_login) | A few questions, each with a usual answer | `gh auth status` says how things are | Say the state, and how to repair it |
| [Linear](https://linear.app/docs/start-guide) | A short form, then a list made of real issues ([teardown](https://useronboarding.academy/onboarding-teardowns/linear), by others) | A [demo workspace](https://linear.app/demo) to look around in, a guide for people who join a team | The demo is beside your data, not in it |
| [OpenClaw](https://docs.openclaw.ai/start/bootstrapping) | The agent's first turn is a short talk about a name and a style | Runs once. Can be skipped. | Its [instruction](https://docs.openclaw.ai/reference/templates/BOOTSTRAP): "The user's request always comes first." |
| [Amplitude](https://ui-patterns.com/blog/onboarding-is-becoming-a-conversation) | Hands setup to your coding agent with a prompt that it wrote, and waits for a real event | Not read | A prompt is a way to set up, a real event is the proof |

**Not read:** Cursor's, Raycast's, Arc's, Dia's, Figma's and Obsidian's own documentation of their first start.

## The hard cases

| Case | What follows |
| --- | --- |
| No engine yet, or none signed in | Nothing that guides may need a model. Lab says which it found and the command that signs in. It never signs in for you. Everything but conversations and runs works. |
| The guide costs tokens and can be wrong or slow | Offered, with what it does and about what it costs. The field stays. "Stop" works. A block that is wrong is [shown as written](../blocks-in-answers.md). |
| Several engines | All are listed. One that answers is enough. A broken one says why and blocks nothing. |
| No Git identity | Lab already checks it before it commits to your Lab repository, and names the two commands. Ask at the start, not at the first run. |
| No repository at hand | An [empty folder](../decisions/0055-where-a-conversation-works.md) works for a conversation. "An example" makes a tiny repository in Lab's own folder, marked as one. |
| A colleague's Lab repository | No tour. A list of what is still missing on this computer, each with "Set it up" ([0101](../decisions/0101-shared-and-yours.md)). |
| Back after a month | No tour. Today says what finished and what waits. Each engine is tried again, and only a failure is said. |
| Another way of working | Nothing is forced ([0081](../decisions/0081-every-way-of-working.md)): every step can be left, and Lab without a factory or a run is a normal Lab. |
| Keyboard and screen reader | A list on the page is read like any page. Overlays that dim the page have to move and give back the focus, which [goes wrong](https://bugzilla.mozilla.org/show_bug.cgi?id=1788253). Help that repeats stays in the same place ([WCAG 3.2.6](https://www.w3.org/WAI/WCAG22/Understanding/consistent-help.html)). |
| Phone width | One column, the same order. Nothing that hangs next to a control. |

## Four options for Lab

Lines are rough changed lines of code and tests. **There already** is what the option builds on: conversations in a private copy or an empty folder, [blocks with `choice` and `form`](../blocks-in-answers.md), Today, the Git identity check, and the text that says which files a product needs.

| | Minute 0 | Minute 1 | Minute 3 | Minute 10 |
| --- | --- | --- | --- | --- |
| **A. Fixed and guided:** a wizard without a model | "Welcome", step 1 of 5 | Engine found and tried | Folder chosen, checks confirmed | A run of a factory that comes with Lab has started |
| **B. Conversation with blocks** | A new conversation that already asks | The agent has read the folder and offers choices | It works on one | A change in a private copy. Without a working engine: nothing. |
| **C. Both halves** | One page "Get ready": engines found, each with its state | A folder is chosen. "Look at it with me" | Choices from the repository | A result, and "Make it a run". "First steps" on Today has two ticks. |
| **D. Only good empty places** | Today, with each empty panel saying what belongs there | "Add a product": choose a folder | A conversation, started by yourself | Whatever they found. Runs says what a factory is and offers one. |

| | Rough lines | Needs besides what's there | What can go wrong |
| --- | --- | --- | --- |
| **A** | 1,800 | Finding and testing engines, choosing folders, a factory that comes with Lab | Clicked through without understanding. Forces one way of working. Every new step makes it longer. |
| **B** | 400 | The prompt, a button | Nothing without a sign-in. Slow or wrong answers are the first thing seen. About 15,000 to 60,000 tokens (our guess from experiment 62: a first request had about 4,600, a conversation with a block 13,000 to 17,000, and this one reads a repository). |
| **C** | 1,900: page 900, conversation 250, list 350, empty places 400 | As A, without the wizard | Two things to keep up to date. The conversation can feel like a second wizard. |
| **D** | 800 | Buttons that add a product and an engine | Nobody finds the point of Lab: a run that is checked. "Done when" of step 20 is unlikely. |

**Recommended: C, built from D upwards, with the conversation as a button.** D is its ground and helps by itself. B alone fails at the hardest moment, before a model answers. A makes one path and asks everybody to walk it.

**What changed against the first idea** (a fixed part, then a conversation that begins by itself):

| First idea | Instead | Why |
| --- | --- | --- |
| The conversation begins as soon as an engine answers | A button, with what it will do and cost. Your own words in the field go first. | Tokens are the person's, and help that people start themselves is finished more often |
| Steps one after the other, each with a button | One page whose rows check themselves. A button only where there is something to do. | Nothing to click through when all is well |
| Two or three questions | One, after reading, with choices from the repository | A question before reading can only be general |
| "First steps" on Today | The same, with three or four rows, closed with one press | Most lists aren't finished, so it must not nag |

**Trying an engine** has two depths. Starting it and opening a session costs nothing and finds most failures. Only a message shows that the sign-in and the model work, at about 5,000 tokens, so that is a button that says so.

## When to build it

| When | What | Why then |
| --- | --- | --- |
| **Now,** before the other parts | Empty places with one button. In a new conversation on a product, "Look at this repository with me". | Both help today, and the button tests the prompt on real repositories for about 300 lines |
| **After workspaces** | "First steps" on Today | Today's panels may become a workspace file, and the list shouldn't be built twice |
| **After Claude Code** | The page "Get ready", with each engine that is found | [Step 27](../plans/wave-4-the-working-day.md#step-27-claude-code) builds finding it and its words |
| **After "Set it up"** | The list for a colleague's repository | It is that form |
| **Last, in step 20** | Creating the Lab repository, a factory that comes with Lab, then watching people | "A finished run without help" needs both |

## The prompt that Lab brings

A first draft, in English. What Lab puts into the field now is [`look.md`](../../ui/shell/src/talk/look.md), and how it did is [experiment 66](../experiments/0066-the-first-conversation.md). It is what the button puts into the field, so the person sees it before sending.

````text
This is my first conversation in Lab. Get me one small, real result from this folder.

If I ask for something else, do that and drop the rest of this.

1. Look around without changing anything: the README, how it is built and tested, the last ten commits. Stop after about ten tool calls.
2. Say in three sentences what this is, and what you couldn't find out.
3. Ask once what to do first, with up to four options from what you saw, each done in ten minutes. One of them only explains something. Use your question tool, or end with:

```lab
{"show":"choice","label":"What first?","options":[{"title":"…","note":"…"}]}
```

4. If you need more for that option, ask once, with at most three fields:

```lab
{"show":"form","label":"…","fields":[{"name":"…","label":"…","type":"text"}]}
```

5. Do it. If you changed something, run the checks you found, and say so if they can't run here. Install nothing and push nothing.
6. Report in at most five lines: what you did, how you checked it, where I see the change. Add that I can keep it as a branch or make it a run.

Then stop. Don't suggest more work, don't explain Lab unless I ask, and don't write settings or instruction files.

If there is nothing here to read, say so and ask what I want to make.
````

**To measure first,** as in the trials of blocks: does it stop, how long until the choices, how many tokens, are the options real and small, and does a model take its own question tool (in experiment 62 a foreman always did, which is fine here).

## Not read

The papers behind NN/g's summaries, the full report of Chameleon, any study of first starts of developer tools, and any measurement of accessibility of a tour.
