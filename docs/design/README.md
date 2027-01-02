# Design

How Flab looks. The reasons are in [0018](../decisions/0018-layouts-and-themes.md) and the history in [experiment 10](../experiments/0010-interface-styles.md).

**The prototypes are pictures you can click through.** They use sample data, and only the navigation works. Open them from a copy of the repository, in a browser. They load their typefaces from Google Fonts and fall back to system fonts offline. Each theme shows another place for the navigation. In Flab that is a separate setting.

![The six workspaces in Paper](paper.webp)

![The six workspaces in Night](night.webp)

## Workspaces in four themes

| | Today | Work | Runs | Factories | Experiments | Tools | Phone |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Paper** | [open](prototypes/paper-today.html) | [open](prototypes/paper-work.html) | [open](prototypes/paper-runs.html) | [open](prototypes/paper-factory.html) | [open](prototypes/paper-experiment.html) | [open](prototypes/paper-tools.html) | [Today](prototypes/paper-today-phone.html), [Work](prototypes/paper-work-phone.html), [Runs](prototypes/paper-runs-phone.html) |
| **Night** | [open](prototypes/night-today.html) | [open](prototypes/night-work.html) | [open](prototypes/night-runs.html) | [open](prototypes/night-factory.html) | [open](prototypes/night-experiment.html) | [open](prototypes/night-tools.html) | [Today](prototypes/night-today-phone.html), [Work](prototypes/night-work-phone.html), [Runs](prototypes/night-runs-phone.html) |
| **Ink** | [open](prototypes/ink-today.html) | [open](prototypes/ink-work.html) | [open](prototypes/ink-runs.html) | [open](prototypes/ink-factory.html) | [open](prototypes/ink-experiment.html) | [open](prototypes/ink-tools.html) | [Today](prototypes/ink-today-phone.html), [Work](prototypes/ink-work-phone.html), [Runs](prototypes/ink-runs-phone.html) |
| **Blueprint** | [open](prototypes/blueprint-today.html) | [open](prototypes/blueprint-work.html) | [open](prototypes/blueprint-runs.html) | [open](prototypes/blueprint-factory.html) | [open](prototypes/blueprint-experiment.html) | [open](prototypes/blueprint-tools.html) | [Today](prototypes/blueprint-today-phone.html), [Work](prototypes/blueprint-work-phone.html), [Runs](prototypes/blueprint-runs-phone.html) |

Paper and Night are the default, and Ink and Blueprint optional.

| Workspace | Layout |
| --- | --- |
| **Today** | A short summary: what needs you, agenda, what you're on now |
| **Work** | A conversation with its tools beside it |
| **Runs** | A control room with many panels |
| **Factories** | A canvas with the stages, next to the YAML that says the same |
| **Experiments** | A case-by-case table, with anything that got worse highlighted |
| **Tools** | Your tools, a live preview, a form, and "Ask an agent": a conversation with what it makes beside it |

![Ink](ink.webp)

![Blueprint](blueprint.webp)

## Four layouts

The first round, before choosing a layout for each workspace.

| Layout | Desktop | Phone | Used for |
| --- | --- | --- | --- |
| Conversation | [open](prototypes/layout-conversation.html), and [each state of it](prototypes/conversation.html) | [open](prototypes/layout-conversation-phone.html) | Work |
| Control room | [open](prototypes/layout-control-room.html) | [open](prototypes/layout-control-room-phone.html) | Runs |
| Columns | [open](prototypes/layout-columns.html) | [open](prototypes/layout-columns-phone.html) | Not used by default. Good for following a thread from one thing to the next. |
| Canvas | [open](prototypes/layout-canvas.html) | [open](prototypes/layout-canvas-phone.html) | Factories, and the lines while arranging a layout |

## Extending Flab

[One screen made only of panels](prototypes/extending-lab.html). Add a panel with a form, ask an agent for one, rearrange, change one of Flab's own tools, or add a new kind. The side panel shows the files each action writes. The agent is simulated.

## Making by talking

Making by talking was accepted on 28 December 2026, and how the queue works on 30 December 2026. [The first part of the queue](../plans/live-making.md#10-the-queue), a preview that opens by itself, the engine in the field, and "Ask an agent" with one tool beside it are built ([the plan](../plans/live-making.md#the-parts)). Each plays by itself: press "Play", or go through it with the arrows. They need no network, switch between Paper and Night, and all data in them is made up.

| | What it shows |
| --- | --- |
| [From one tool to a workspace](prototypes/live-making.html) | One conversation for all of it: a tool from "Ask an agent", a list at its left, a second tool below, pointing at a panel, moving one yourself, "Undo", and one "Keep". Also on a phone. |
| [A tool](prototypes/live-tools.html) | "Ask an agent" as a conversation, the preview beside it, a version that fails and is repaired, another model, pointing, "Keep". Also on a phone. |
| [A workspace](prototypes/live-workspace.html) | The sentence of [the film](../../README.md), "Show my runs as a factory floor", with the panel that Claude Code wrote then, [unchanged](../../examples/tools/factory-floor-one-sentence). A place, a plain version, the floor, using it, and then changes with marks, one undo for each step, a command that asks, and "Keep" for all. The waiting plays 8 times faster. **Press "Waiting 8 times faster", and it takes as long as it is,** under 4 minutes in all. That the first agent needed 92 seconds and a small change 11 was measured. The times in between are aims. |
| [The queue](prototypes/live-queue.html) | Four conversations at once: answering, going on, a reply while you write, a permission, putting one off, staying in one |
| [On a phone](prototypes/live-phone.html) | "Talk" and "Look", one after the other. The queue has its own look at this width too. |

## Theme values

The values are in the theme files: [Paper](../../ui/themes/paper.yaml), [Night](../../ui/themes/night.yaml), [Ink](../../ui/themes/ink.yaml) and [Blueprint](../../ui/themes/blueprint.yaml). They come from the prototypes. A few colours of kinds are darker, because they were hard to read on some backgrounds.

### The theme file

A name says what a value is for, never which component uses it. Every value is needed, except `dots`. A name that isn't part of the format is an error, and so is a value that isn't a colour, a number or a typeface. A theme can't load anything.

```yaml
name: Paper
scheme: light                 # light or dark. Decides what the browser draws itself, such as scrollbars.

colors:                       # "#rrggbb", or "#rrggbbaa" with transparency
  background: "#ffffff"       # behind the panels
  dots: "#b6bfca"             # a pattern on the background. May be left out.
  panel: "#ffffff"            # a panel, a dialog
  code: "#fafafa"             # code, logs, diffs
  quiet: "#f1f3f5"            # a normal button, the empty part of a bar, a row under the mouse
  line: "#e5e7eb"             # around panels and between rows
  text: "#111827"
  text-quiet: "#4b5563"       # what you read second
  accent: { fill: "#2563eb", text: "#ffffff" }      # the one main action on a screen
  selected: { fill: "#e8effd", text: "#1d4ed8" }    # what is selected or running. The text is also for links and the focus ring.
  good: { fill: "#e9f8ef", text: "#166534" }
  attention: { fill: "#fef3e2", text: "#92400e" }   # needs you
  bad: { fill: "#fef2f2", text: "#b91c1c" }
  added: { fill: "#ecfdf3", text: "#166534" }       # lines in a diff
  removed: { fill: "#fef2f2", text: "#b91c1c" }
  measure: "#2563eb"          # a bar or a line without groups
  groups:                     # bars and lines of up to six groups, such as factories. In this order.
    a: "#4c85b9"
    b: "#d9367b"
    c: "#6e8201"
    d: "#8138c2"
    e: "#00428b"
    f: "#702a3b"
  navigation: { fill: "#f6f7f9", text: "#374151" }
  navigation-selected: { fill: "#e8effd", text: "#1d4ed8" }
  kinds:                      # one colour for each kind of thing
    product: "#0f7b4f"
    work: "#b8400b"
    run: "#235fe0"
    factory: "#7a3fb0"
    experiment: "#0b7285"
    tool: "#4a5563"

type:                         # typefaces in order of preference, sizes in pixels
  text: Inter, system-ui, sans-serif
  title: Inter, system-ui, sans-serif
  answer: Inter, system-ui, sans-serif              # answers from an agent
  code: JetBrains Mono, ui-monospace, monospace
  size: 14.5
  size-small: 13.5
  size-code: 12.5
  page-title: { size: 24, weight: 600, spacing: -0.015 }    # spacing in em
  panel-title: { size: 15, weight: 600, spacing: 0 }

shape:                        # pixels
  panel: 18                   # corners of a panel
  button: 999
  item: 10                    # corners of a row, a code box
  label: 999                  # corners of a state
  border: 1                   # line around a panel
  title-line: 0               # line under a panel's title
  shadow: none                # as in CSS, with colours as above

space:                        # pixels
  page: 18                    # around the page
  gap: 16                     # between panels
  panel: 16                   # inside a panel
```

**Which text goes on which background**

| Text | May lie on |
| --- | --- |
| `text`, `text-quiet`, the `text` of `selected`, `good`, `attention`, `bad`, `added` and `removed`, and every kind | `background`, `panel`, `code`, `quiet` and the `fill` of `selected` |
| `text`, `text-quiet` and the state's own `text` | The `fill` of `good`, `attention`, `bad`, `added` and `removed`, wherever that lies |
| The `text` of `accent`, `navigation` and `navigation-selected` | Only its own `fill` |

A test computes the contrast of all these pairs in every theme. The lowest are 4.59 in Paper, 5.13 in Night, 5.47 in Ink and 4.98 in Blueprint. A pair that isn't in the table isn't promised.

**Bars and lines** use `measure`, `groups`, and the `text` of a state, never `accent`. They may lie on the same five backgrounds, with a contrast of at least 3 to 1. The lowest are 3.39 in Paper, 3.17 in Night, 3.37 in Ink and 3.06 in Blueprint.

**Groups** are for things of the same sort, such as three factories in one chart. They get `a` to `f` in order, and later ones `text-quiet`. A group's name is always next to its colour. The same test checks three things in every theme:

| What | Difference needed | Lowest |
| --- | --- | --- |
| Every pair of groups | 15 | 19.3 |
| Every pair, as people without red or green cones see it | 8 | 10.1 |
| Every group next to the `text` of a state | 10 | 11.1 |

The difference is 100 times the distance in the OKLab colour space. Two is barely visible.

**In CSS** the name of a variable is the path in the file, joined with dashes, after `--flab-` and without `colors`: `--flab-text`, `--flab-good-fill`, `--flab-kinds-run`, `--flab-type-code`, `--flab-space-gap`. Flab adds one: `--flab-space-frame` is `space.panel`, but at least 10 px. A tool uses it at its edges, so that a selected row has room around its words.

**Typefaces.** Flab ships Inter, Source Serif 4, JetBrains Mono, Geist, Red Hat Text and Red Hat Display, all under the SIL Open Font License, with Latin letters and no separate italics. Any other typeface has to be installed on the computer.

**In the build.** The theme files are built into the shell. A mistake in one stops the build and says where it is. The typefaces come from the Fontsource packages, and their licences are part of the build.

**In a tool.** Flab sends the whole theme over the tool's message port: the variables, and the typefaces as bytes. The same function applies it in the shell and in `@forkline/flab-tool`, so a change needs no reload. A tool that doesn't use `@forkline/flab-tool` gets the same message, but has to apply it itself. A theme weighs 100 to 280 KB, and every open tool gets a copy.

## Navigation and width

Where the navigation sits is a setting of its own: narrow bar, side, top or dock. The narrow bar is the default since 2 January 2027, and is the same in every workspace. Until then it was at the side and narrow only in Work, so it changed its width with each way from Work to another one.

| Width | What changes |
| --- | --- |
| 1200 px or more | Nothing |
| 1000 to 1199 px | In Work, the lists give way while something that you opened is at the right of the conversation |
| 760 to 999 px | The same, and the side navigation becomes the narrow bar |
| Below 760 px | Navigation at the bottom with Today, Work and Runs. One tool at a time. Selecting something opens the tool that shows it. Factories, Tools, Setup and Settings are in the commands. Today has a link to Setup while something is left there, and then to Settings, where one part is a page. |

## Rules

- One main action on a screen.
- Text and controls keep a contrast of at least 4.5 to 1.
- Controls are at least 44 px high on a phone.
- You can reach every control with the keyboard, and always see where you are. Ctrl+K opens the commands, Ctrl+Shift+O a new conversation and Ctrl+I a new work item, also from inside a tool. Ctrl+F finds words in the conversation that is open, also in a tool that can be searched. ``Ctrl+` `` shows and hides the terminal of a conversation, also from inside a tool of Flab's own. Ctrl+Z and Ctrl+Shift+Z undo and redo while arranging. These are the usual keys, and Settings has the same list and changes them ([0014](../decisions/0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change)). Hints show the keys that count.
- Colour never carries a meaning alone. A state always has a word too.
- No sideways scrolling at 390 px. Code and tables scroll inside their own panel.
- A bar for a limit shows its share of the limit.
- Text says what happened and what you can do, in plain words.
- A button stands after the text that it acts on, about 20 px from it, or directly below it, however wide the screen is. Where several rows have the same action, their buttons stand in one column, right after the widest text. A list of the tool library with more than 100 rows keeps each row’s buttons after its own text instead, because one column means drawing every row. The title of a page has its buttons beside it. On a phone, only “New work item” and “Commands” are beside it, and the others have a row of their own below. [Why](../decisions/0018-layouts-and-themes.md#where-a-button-stands).
  - Not meant: what closes a panel or a dialog or opens its menu, which is in the corner; numbers and dates in the columns of a table; dialogs, and anything narrower than about 760 px, where the edge is near.
  - Text to read and forms are no wider than about 70 characters. Code, maps, tables, terminals and conversations may use the whole width.
  - In CSS, from `@forkline/flab-tool/base.css`, which the shell and the tools share: `.flab-beside` for a text and what acts on it, `.flab-aligned` for a list of rows with `.flab-act` in each, and `--flab-reading-width`.

## Forms

For Setup, Settings and every form in them, from the components in `ui/shell/src/form/`. [Why](../decisions/0102-first-start-without-a-tour.md#setup-and-settings-share-nothing).

**What is shown**

- What is fine is a line: its name, and what it is now. No word for "ready".
- What needs somebody has a word on a coloured fill, and its line is the one that is open. At most one line is open at a time. Which one is decided as the page comes: an answer that arrives later changes the word, and moves nothing.
- A working value is filled in wherever there is one. A choice with only one answer isn't asked.
- What few need is behind "More options", and what only explains, such as a path or a file, behind "Details". Never more than one such step.
- What somebody agrees to is never hidden: what would change in a file, what a connection may do, and whether something is shared.
- What is missing before a form can help, such as a program or a sign-in, comes before the form, with its command to copy and "Check again".

**Words**

- A name is in the words of the person, not of a file: "Search, as on GitHub", not "Filter".
- At most one line of help below a field, and only if the name doesn't say it. It never repeats the name.
- An example is below the field and starts with "Such as", because inside the field it would be gone with the first letter. Only where several fields are in one line, such as the name and command of a check, is it inside.
- A button says what it does. "Review" shows what would change before anything does, the button after it is called after what it does, such as "Add the product", and "…" means that a question comes first.

**Places**

- The name is above the control, then the control, then what is wrong, then the help. The same in every form.
- Buttons are at the end of a form, at the left, and the main one is the first.
- What is wrong is said beside its field in Flab's own words, and the first such field gets the keyboard. **A form has `novalidate`:** the browser's own bubble covers what is around it, and in Flab's window it can hang at a field that has scrolled away.
- With the field, all that is said about it comes into view. A browser only looks at the field's box, so in a low window the message would stay below the edge.
- What Flab would do stays on the page until what it did is there too. The form doesn't come back in between, and Enter in one of its fields asks nothing new.
- A press on what opened by itself less than a moment ago leaves it open: somebody aimed at it while it was closed. The next press closes it.
- A setting is saved at once, says "Saved", and offers Undo. A form with several fields has a button. No page mixes the two for one value.
- What somebody typed stays when they look elsewhere and come back.
- Every field that opens a list has the same arrow at its right end. A choice of only yes and no is a box to tick.
- What would change in a file is shown as its lines, with the lines of Git's own format said in words. Above them is one sentence on what it means.
- The keyboard is led to a heading or a line, so that it is read out, and nothing is drawn around it. Only what can be pressed has a ring.
- A list that opens is above everything and fits between the edges of the window.

## Arranging a workspace

Built. The reasons are in [0099](../decisions/0099-a-workspace-is-a-file.md#arranging). "Arrange" is in the heading, in the menus of a workspace without one, and in the commands. `Place` in the bar of each panel has every operation in words. The rest is quicker.

| | Pointer or touch, on a large screen | Keyboard, with the panel's bar in focus |
| --- | --- | --- |
| Choose a panel | | Arrows |
| Move, split | Drag the bar over another one. It shows six places with their names: left, right, above, below, as a tab, swap. | `Shift` and an arrow. At the edge, it gets a column of its own. |
| Swap, tabs | The two in the middle | `Enter` opens "Place" |
| Resize | Drag the line between two | `Alt` and an arrow, 5% each |
| Remove | `✕` | `Delete` |
| Undo, redo | Buttons | `Ctrl+Z`, `Ctrl+Shift+Z` |

- **Splitting is adding:** "Add a panel" asks what goes there, and where: a tool. A new panel with the form comes later.
- **Undo** goes back 50 steps. "Put back" returns to how it was before you began, also after "Done". `Escape` puts back and ends arranging.
- **On a phone, arranging is a list** with "up", "down" and `⋯` for each panel. The order there is `phone`, and the large screen stays as it is. Adding and removing are for both, and it says so.
- **Connections:** every bar says in words what its panel follows, and "Place", or `⋯` on a phone, changes it. The button "Connections" also draws lines from the one that selects to the ones that follow, in the colour of the kind.
