# Flab UI

| Folder   | What it is                                                                           |
| -------- | ------------------------------------------------------------------------------------ |
| `tool`   | `@forkline/flab-tool`, the library a tool imports. No framework needed.              |
| `shell`  | Flab's page. It puts tools in slots and answers their requests.                      |
| `tools`  | Our tools. They get no shortcuts.                                                    |
| `themes` | The four themes. The [format](../docs/design/README.md#the-theme-file) is in Design. |
| `tests`  | Browser tests, a tool that misbehaves on purpose, and one to try blocks in           |
| `bench`  | Isolated frame against the same tool mounted directly, and blocks with a lot of data |

```sh
pnpm install
pnpm exec playwright install chromium   # once
pnpm dev          # http://localhost:5180 with your running Flab, reloads a tool when its files change
pnpm dev:sample   # the same with sample data, without Flab
pnpm test         # PORT=... to use another port than 5190. Builds everything first, Rust included.
pnpm test:webkit  # the core tests in WebKit, as in the desktop app. See below.
pnpm lint
pnpm typecheck
pnpm bench        # about 30 seconds, Linux only
pnpm bench:blocks # the same, for a large table and a long log
pnpm bench:conversation # half a minute, the real tool with 100 messages. More in bench/conversation.ts.
pnpm screenshots  # every theme and width, into screenshots/ or $SCREENSHOTS. "pnpm screenshots blocks" does only those.
```

## Developing with real runs

1. Start Flab: `flab serve`.
2. Start the page: `pnpm dev` in `ui/`.
3. Sign in. `flab open --no-browser` prints a link. Change its port from 7373 to 5180 before you open it.

- The development server passes `/api` on to `http://localhost:7373`. `FLAB_URL=http://localhost:7400 pnpm dev` uses another one.
- Flab answers only its own page, and the server can't pretend to be it for everyone. So it first makes the same check for the development page, and refuses any other web page. See `shell/server/proxy.ts`.
- Tools from the Flab repository work here too. The core builds and serves them, and the development server passes that on.
- To try things without touching your own Flab, start it with a data folder of its own: `FLAB_DATA_DIR=/tmp/try-flab flab serve --port=7400`. `flab open` and `flab run` need the same variable.

Sample data is a build of its own (`dist-sample`), with a line at the top that says so. The page inside `flab` has the same data in a file of its own, which it only loads for a preview [with made-up data](../docs/decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything).

## Making a tool

[Your first tool](../docs/extensions.md#your-first-tool) says how to make one in your Flab repository, and what its `extension.yaml` can have.

A tool that comes with Flab is a folder in `tools`, with the same file. It has a build of its own with Vite, into `dist/`. In this repository, `pnpm dev` loads it again when that changes.

```ts
import { connect } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()

flab.watch('run', async (run, view) => {
  document.body.textContent = run ? (await view.read(run)).title : 'No run selected'
})
```

`watch` runs again when the input points at something else. A read that is still on its way then never settles, so old data can't overwrite new data. The entries of a conversation and evidence only grow or never change, so they still arrive as long as the input points at the same thing.

### Showing what changes

`watch` also runs again when something that the tool has read is different now, with `view.isUpdate` set to `true`. The code above already shows a new title by itself. Use `isUpdate` to keep what a person is doing, such as an open section. A tool never hears about things that it hasn't read. See [0017](../docs/decisions/0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again).

### What a tool can do

| Call                                                                | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `view.read(ref, offset)`                                            | Reads one thing. Large evidence comes in parts: go on from `next` until it's missing.                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `view.list(kind, of)`                                               | Lists what there is of a kind, such as the runs of a product                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `view.query(query)`                                                 | Asks one question about many things, such as the cost of each factory. See [A panel](../docs/extensions.md#a-panel).                                                                                                                                                                                                                                                                                                                                                                                                |
| `view.entries(conversation, options)`                               | Reads what was said and done in a conversation, a page at a time. See below.                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `view.changes(conversation, { turn })`                              | The files that a turn changed, or the whole conversation without `turn`, and the `patch` with their lines, which is a `flab/evidence`.                                                                                                                                                                                                                                                                                                                                                                              |
| `view.follow(conversation, options, show)`                          | Gets what is new in it, as it arrives                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `flab.watchComments(input, show)`                                   | The comments that this tool put at the field of this conversation with `flab/conversation.comment`, and that still wait there. See [comments at the field](../docs/extensions.md#comments-at-the-field).                                                                                                                                                                                                                                                                                                            |
| `view.history(work)`                                                | Every change of a work item, the oldest first                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `flab.request(action, target, values)`                              | Does an action from `requests`, right after a press in the tool. Cancelling a run asks first, and so does everything where Flab can't tell for certain that somebody pressed. The answer is `done`, `refused` with a `reason`, `declined` by the person, or `unknown` when nobody knows whether it happened. An action that a tool added runs a command, so it can also be `failed`, and the person may have to allow that command first. `flab/work.change` is `outdated` if someone changed the same field since. |
| `flab.run(command, values, { signal })`                             | Runs a command from `commands`. See below.                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `flab.create(kind, data, id)`                                       | Saves a thing that every tool can read. See below.                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `flab.change(ref, revision, data)` and `flab.remove(ref, revision)` | Replaces all of its data, or removes it                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `flab.publish(event, about, data)`                                  | Tells every tool that has the event in `listens`                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `flab.on(event, hear)` and `flab.events(event)`                     | Hears each one from now on, and reads the last ones                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `flab.describe(kind)`                                               | The title and row that some tool gave a kind                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `flab.show(ref)`                                                    | Goes to where Flab shows this: a run in Runs, a work item or a conversation in Work. Only after a click or a key.                                                                                                                                                                                                                                                                                                                                                                                                   |
| `flab.newWork()`                                                    | Opens Flab’s field for a new work item, as Ctrl+I does. For a button in a place that is empty.                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `flab.open(address)`                                                | Opens a link, right after a press in the tool. An address that is in a ticket opens at once. For any other, the person says yes once for each server. Flab asks each time where it can't tell for certain that they pressed in the tool, such as in Firefox and Safari.                                                                                                                                                                                                                                             |
| `flab.select(name, ref)` and `flab.onSelected(name, show)`          | Tells the tools that follow this one what you selected, and hears when Flab selects something                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `flab.store`                                                        | Keeps small things for this tool in Flab, such as a sort order. All your browsers share them.                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `flab.settings`                                                     | The values of the `settings` in `extension.yaml`, as they are now: yours, else the workspace file’s, else the first choice, and empty without one. Only your own. `flab.onSettings(hear)` says when one changed, without loading the tool again. See [settings](../docs/extensions.md#settings).                                                                                                                                                                                                                    |
| `needsYou(facts, now)` and `readFacts(view, kinds)`                 | What needs the person, by the same rules as Today, and what couldn’t be read. See [0019](../docs/decisions/0019-today.md#what-needs-you).                                                                                                                                                                                                                                                                                                                                                                           |
| `asTimePasses(look)`                                                | Calls this every 20 seconds, because midnight and a moment come without any news                                                                                                                                                                                                                                                                                                                                                                                                                                    |

### Following a conversation

```ts
flab.watch('conversation', async (conversation, view) => {
  if (!conversation || view.isUpdate) return
  const { entries, end } = await view.entries(conversation, { limit: 50 })
  show(entries)
  await view.follow(conversation, { after: end }, (parts) => add(parts))
})
```

- **A part is a new entry, all of an entry that changed, or text to add to one:** `{ entry: 412, add: 'rounds each line' }`. The number `n` of an entry never changes.
- **Begin once for each conversation.** It goes on when `watch` runs again with `view.isUpdate`, and ends when the input points at another one.
- **Nothing piles up.** While `show` works, what is new is put together. If it gives back a promise, Flab waits for that too.
- **Older entries** come with `{ before: entries[0].n }`, as long as `more` is true.
- **A step that is one of Flab's own operations** has `operation`, such as `show_tool`, and `about`, such as the name of the tool. The engine's name for it is for the agent, so `sayOperation` gives the words for people. `path`, `command`, `new` and `bytes` are there if the engine says them.
- **A message can have `pictures`,** each with `name`, `mime`, `bytes`, `width` and `height`. `view.picture(conversation, id)` gives its bytes, for now only to Flab’s own tool. Any other shows the name.
- **Other agents** are one entry each. `{ agent: id }` gives the entries of that one, and `{ agent: 'all' }` those of all.
- **All texts come from a person, a model or a program.** Show them as text, and never as HTML.

See [0017](../docs/decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new).

### Sharing things

```ts
const made = await flab.create('acme/note', { text: 'Traffic doubled' })
if (made.result === 'done') await flab.change(made.ref, made.revision, { text: 'Traffic tripled' })

flab.watch(async (_, view) => {
  const notes = await view.list('acme/note')
})
```

- **`outdated` means that somebody was faster.** Nothing was saved. Read again, and decide what to keep.
- **`refused` has a `reason`,** for instance because the data is larger than 256 KB.
- **`watch` without an input** is for a tool that follows nothing. It runs again when something that it read is different.
- **A tool can only ask for an action after a click or a key in it,** and gets no more than two questions in three seconds.

See [New kinds](../docs/extensions.md#new-kinds).

### Running a command

```ts
const answer = await flab.run('report', { since: '7d' })
if (answer.result === 'done') console.log(answer.output)
else console.log(answer.reason)
```

The command is in `commands` in `extension.yaml`. See [Extending Flab](../docs/extensions.md#a-tool-that-runs-commands). The first time, Flab asks the person, and `run` waits for the answer.

| `result`   | What happened                                                                                                          |
| ---------- | ---------------------------------------------------------------------------------------------------------------------- |
| `done`     | It ended with 0. `output` is what it printed, and `errors` is what it wrote as warnings.                               |
| `failed`   | It ended with another `code`, or didn't start. `output` and `errors` are there too.                                    |
| `stopped`  | Flab ended it, `by` its `time`, its `output`, the `tool` or the `person`. For the first two, what it printed is there. |
| `declined` | The person doesn't allow it                                                                                            |
| `refused`  | It didn't run, for instance because a value is missing                                                                 |
| `unknown`  | Flab stopped answering, so nobody knows how far it came                                                                |

- **In `watch`, use `view.run`.** It ends the command when the input moves on, and drops the answer.
- **`{ signal }` as the third argument** ends a command earlier.
- **Three commands of a page run at once,** and the others wait. A tool can have ten that aren't finished.
- **Output before the end** needs `follows: true` in `extension.yaml`, and `{ onText }` as the third argument. It gets each piece as the command prints it, and `output` is empty in the end. Two commands of a page can do that at once.

## Using blocks

`@forkline/flab-tool` has tables, charts, logs, forms and more. [Blocks](../docs/blocks.md) describes them. "Open Blocks" in the commands shows all of them, each with its shortest example, from `tools/blocks/src/examples`.

```ts
import { connect, list } from '@forkline/flab-tool'

const flab = await connect()
const runs = list(document.body, { label: 'Runs', onSelect: (run) => console.log(run) })
runs.show([{ id: 1, title: 'Fix the rounding', state: 'waiting' }])
```

A tool contains only the blocks it uses, if its bundler removes unused code. Flab and Vite do.

| To change                                       | Look in                                      |
| ----------------------------------------------- | -------------------------------------------- |
| What all blocks share: states, updates, buttons | `tool/src/blocks/block.ts`                   |
| One block and its style                         | `tool/src/blocks/<name>.ts`                  |
| Its example, and what else the page shows       | `tools/blocks/src/examples` and `samples.ts` |

## Looking like the rest of Flab

`connect` puts the theme on the page and keeps it up to date, typefaces included. Use its variables:

```css
.late {
  background: var(--flab-attention-fill);
  color: var(--flab-attention-text);
}
```

- `import '@forkline/flab-tool/base.css'` adds the look of plain text, buttons, labels and the focus ring. It's optional.
- Use `--flab-space-frame` at the edges of your page. The panel around it has no padding of its own.
- Controls are at least 44 px high, and a narrow frame can also be on a large screen. So use `@media (width < 640px)` for the room you have, not to detect a phone.
- The keys of Flab's actions belong to Flab, such as Ctrl+K for the commands, Ctrl+I for a new work item and ``Ctrl+` `` for the terminal of a conversation, which does nothing from a tool that isn't Flab's own. A person can change them, and your tool never gets to hear them. The keys for finding, such as Ctrl+F, are yours and the browser's until your tool calls `flab.onFind`. Then Flab takes them and calls you.

Without the library, the theme is `theme` in the first message, and later messages of type `theme` replace it. See `Theme` in `tool/src/protocol.ts`.

## The shell

| Part                                                           | Where                                                                        |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Which panels are in Flab's own workspaces                      | `../crates/flab-core/src/workspaces/*.yaml`, read by `shell/server/`         |
| Their icons, and the pages that no file says                   | `shell/src/workspaces.ts`                                                    |
| Where the panels are                                           | `shell/src/layout.ts` and `WorkspaceView.svelte`                             |
| Which tools are open, and what each one follows                | `shell/src/board.svelte.ts`                                                  |
| Commands                                                       | `shell/src/App.svelte`                                                       |
| Signing in, and the key of this page                           | `shell/src/session.svelte.ts` and `SignIn.svelte`                            |
| What a tool's messages may do                                  | `shell/src/host.ts` and `messages.ts`                                        |
| Talking to the core                                            | `shell/src/core.ts` for requests, `events.ts` for the stream                 |
| What was read, and who has to hear that it changed             | `shell/src/data.ts`                                                          |
| Following a conversation                                       | `shell/src/following.ts`                                                     |
| Talking to an engine, below every tool with `talks`            | `shell/src/talk/`, which begins with `Strip.svelte`                          |
| Why a press counts only for what was there                     | `shell/src/talk/steady.svelte.ts`                                            |
| Kinds, actions and events that tools add                       | `shell/src/shared.ts`                                                        |
| What a panel follows, and what can be done there               | `shell/src/PanelMenu.svelte`                                                 |
| Which daily file a tool shows, for the person only             | `shell/src/DayFile.svelte`                                                   |
| The rules for what needs you                                   | `tool/src/attention.ts`                                                      |
| Sample data                                                    | `shell/src/fixtures.ts`                                                      |
| The list of tools, and their mistakes                          | `shell/src/ToolList.svelte` and `ProblemList.svelte`                         |
| The pages of the Tools workspace                               | `shell/src/ToolsRoom.svelte`                                                 |
| The form for panels                                            | `shell/src/panel-form.svelte.ts`, `PanelPage.svelte` and `Preview.svelte`    |
| “Ask an agent”: the conversation, and what it makes beside it  | `shell/src/MakeTool.svelte`, `Stage.svelte` and `made.svelte.ts`             |
| The same, when it is a workspace: its steps, “Undo” and “Keep” | `shell/src/DraftStage.svelte`, `DraftBar.svelte` and `drafting.svelte.ts`    |
| A request that was made as a run, before that                  | `shell/src/AskedTool.svelte` and `asked.ts`                                  |
| The preview of what an agent made, which opens by itself       | `shell/src/OpenPreview.svelte` and `opening.svelte.ts`                       |
| What such a preview can do                                     | `inPreview` in `shell/src/host.ts`, `preview-copy.ts` and `WouldLine.svelte` |
| Keeping the keyboard out of it, and what a press in it is      | `shell/src/preview-keyboard.ts`                                              |
| Closing one that leaves the page no time                       | `shell/src/page-time.ts` and `opening.svelte.ts`                             |
| What a tool may do, in words                                   | `shell/src/rights.ts`                                                        |
| Choosing a part of a tool                                      | `tool/src/point.ts`                                                          |
| Asking before something in the Flab repository changes         | `shell/src/editor.svelte.ts` and `EditPlan.svelte`                           |
| Theme and place of the navigation, remembered in the browser   | `shell/src/settings.svelte.ts`                                               |
| Reading a theme file                                           | `shell/src/theme-file.ts`, used by `shell/server/themes.ts` during the build |

The address says which workspace is open, such as `#runs`, and which page of it, such as `#tools/history/pods`. A workspace you leave stays open in the background, so its tools keep their place.

## How isolation works

`flab serve` does the same as `shell/server/tools.ts`, and the same tests run against both:

1. **Every opened tool gets a random host**, `<random>.localhost`, or `<random>-<key>.localhost` for one from a Flab repository, on the same port as the shell. Chromium then gives it its own process. Tools that share a host share a process: a loop in one freezes the others, and goes on after its frame is closed.
2. **`sandbox="allow-scripts"`**, in the frame and as a header, so a tool has no origin, storage or cookies.
3. **A policy without network access.** CSP blocks requests. `Connection-Allowlist` blocks what CSP misses: WebRTC, DNS lookups and connections opened ahead of a blocked page. The shell's `frame-src` keeps a tool from navigating its frame elsewhere.
4. **One message port per tool.** The port is the tool's identity. The shell checks each message and compares it with what `extension.yaml` declares. Only one word goes to the window instead, without content, right before a tool asks for an address: a browser opens a window only from there (`shell/src/press.ts`). Any other message to the window stops the tool, apart from those of the script below.
5. **A script of Flab's runs first** in the page of every tool (`shell/server/first.js`). It says over a port of its own that somebody pressed something there, with a key or without one, and never what, so Flab knows a press in this tool from any other. A press with the mouse or a finger it also tells to the window, with a secret that the tool doesn't know, because the port can be too late to keep the keyboard in the tool ([experiment 155](../docs/experiments/0155-the-words-typed-after-a-press-in-a-tool.md)). Flab serves it as `flab-first.js` in the folder of the tool, whatever the tool has under that name. Without this script a tool works too, and Flab asks before it does something for a press.
6. **No frame finds another.** Each is in a shadow tree (`shell/src/Framed.svelte`), so it isn't in `top.frames`, and its `title` is found only through its host. `withKeyboard()` in `shell/src/frames.ts` says which frame has the keyboard, and `document.activeElement` doesn't.
7. **A heartbeat.** After about four seconds without an answer the slot offers a reload. Closing or reloading ends the process.

The page of a server on this computer (`shell/src/LocalPage.svelte`) is in a frame within a page of the core without a script, `/local-page/<id>`, whose policy names that one server ([0111](../docs/decisions/0111-the-page-of-a-server-on-this-computer.md)). Only `flab serve` has it.

`Connection-Allowlist` needs Chromium 152 or later. In other browsers a tool can still send data out through host names or WebRTC, the page warns about that once, and a preview asks before it opens. See [experiment 13](../docs/experiments/0013-tools-in-firefox.md) for Firefox.

## Tests with a real core

`tests/core` starts `flab serve` with a home folder, a Flab repository and a product of its own, and engines that follow a script. Nothing touches your own Flab, and no model is paid. `isolation.spec.ts` and `stuck.spec.ts` run against both servers.

- A core ends when its stdin closes. No test sends a signal to a process.
- A test takes `test` from `base.ts` or `pressing.ts`, never from Playwright. Then each press into a tool waits until the browser has drawn it there ([experiment 72](../docs/experiments/0072-presses-before-a-tool-is-drawn.md)).
- `node tests/core/panel-screenshots.ts` takes pictures of panels, `edit-screenshots.ts` of the Tools workspace, `ask-screenshots.ts` of old requests and the three example tools, `making-screenshots.ts` of “Ask an agent” with how many texts and buttons each screen has, `making-pairs.ts` of the same page beside its prototype, `preview-screenshots.ts` of previews that open by themselves, `tickets-screenshots.ts` of the board of tickets, `pictures-screenshots.ts` of pictures in a message with how soon one is seen, `change-screenshots.ts` of a change beside its conversation, `local-page-screenshots.ts` of the page of a server there, `measure-change.ts` how long a large one takes, and `today-screenshots.ts` of Today.
- `node tests/core/screenshots.ts` takes a picture of every state of a real run, in Paper and Night, at both widths.
- `node tests/core/measure.ts` measures how far the page is behind, `measure-panels.ts` what the queries of panels take, `measure-edits.ts` how long a preview and a change take, `measure-asks.ts` what Flab adds when an agent makes a tool, and `measure-today.ts` how soon Today is there.
- `pnpm ask-a-model` asks a real model for the tools in [`tests/requests`](tests/requests/README.md) and judges them. Without `--start` it only says what it would do.

- `pnpm measure-blocks` asks real models the ten tasks of [step 26](../docs/plans/wave-4-the-working-day.md#step-26-blocks-in-answers), told nothing, the few lines or all about `flab` blocks. Without `--start` it only says what it would send. `--fake` tries it with a scripted engine.

Run `pnpm build:tests` before these.

## Tests in WebKit

The desktop app's window is WebKit, not Chromium ([experiment 81](../docs/experiments/0081-can-flab-be-a-desktop-app-with-tauri.md)). `pnpm test:webkit` runs the `core` tests in Playwright's WebKit, which says that it is the app. Once before that: `pnpm exec playwright install webkit`. It isn't the WebKit of your system, and the window isn't tried by it.

The project is only there with `FLAB_WEBKIT` set, so `pnpm test` doesn't run it. It runs two tests at a time. The checks on GitHub run it for every push to `main` and for the pull requests [whose change needs it](../docs/releasing.md#the-checks), which one of Rust alone doesn't, in 6 parts beside those of Chromium ([experiment 93](../docs/experiments/0093-page-tests-in-webkit-on-githubs-runners.md)).

Playwright's WebKit is newer than any that a system has. So in this project the page and the tools lack what WebKitGTK 2.42 lacks (`tests/oldest.ts`), and `tool/src/engine.ts` fills it in ([experiment 86](../docs/experiments/0086-what-the-oldest-webkitgtk-lacks.md)). In every project, a test fails if a tool of Flab's own shows an error.

**A test with a tool in a loop must not run in WebKit.** There the page and all its tools share one process, so nothing ends the loop, and what the tool sends piles up, about 500 MB each second ([experiment 84](../docs/experiments/0084-what-the-tests-found-in-webkit.md)). Skip it with `oneProcess` from `flab.ts`. In `preview-tricks.spec.ts`, two tests do have a tool there that works in turns with pauses, on purpose: Flab closes such a preview within 30 seconds, and that is what they are about.

| Left out                                                                         | Why                                                                                |
| -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `stuck.spec.ts`, and one test each in `adding.spec.ts` and `talk-tricks.spec.ts` | A tool in a loop                                                                   |
| `previews.spec.ts`: a preview that hung, two tests                               | A tool in a loop                                                                   |
| `previews.spec.ts`: with which data a preview opens                              | The app's window keeps tools offline itself, so Flab doesn't ask there             |
| `isolation.spec.ts`: nothing a tool does reaches the network                     | It starts a Chromium of its own, and reads its net log                             |
| `isolation.spec.ts`: WebRTC cannot send anything                                 | WebKit lets a tool send through WebRTC. The app's window switches that off itself. |
| `arranging-drag.spec.ts`: with a finger                                          | The finger is moved with the DevTools protocol of Chromium                         |
| `stranger.spec.ts`: a program that keeps its connection                          | An open fault ([0027](../docs/decisions/0027-signing-in-a-page.md#consequences))   |

## Tests in Firefox

Firefox can't keep a tool offline, and lets it take the keyboard at any time ([experiment 92](../docs/experiments/0092-was-it-pressed-in-the-preview.md)). `FLAB_FIREFOX=1 pnpm exec playwright test --project=firefox` runs the tests of previews, of the page of a server on this computer, of early presses and of isolation there, after `pnpm build:tests` and once `pnpm exec playwright install firefox`. The checks don't.
