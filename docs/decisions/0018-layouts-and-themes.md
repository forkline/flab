# 0018. Each workspace has its own layout, and all share one theme, which reaches every tool as CSS variables

**Accepted** on 23 December 2026

## Context

We drew four interface styles for the same moment of work: conversation, control room, columns and canvas. Each one suited a different kind of work, and none suited all of them. We then drew four visual themes, each applied to every workspace ([experiment 10](../experiments/0010-interface-styles.md)).

A theme has to reach every tool, and a tool has no network access to fetch typefaces with ([0014](0014-isolated-tools.md)).

**Tools written by other people will use the names of a theme's values, so changing them later breaks those tools.**

## Decision

### Layouts and themes

- **Each workspace has the layout that suits it:** Today is a summary, Work a conversation with tools beside it, Runs a control room, Factories a canvas next to its YAML, Experiments a table of cases, Tools an editor with a live preview.
- **One theme covers all of them,** and Flab passes it to every tool.
- **Paper** (light) and **Night** (dark) are the default and follow the system. **Ink** and **Blueprint** are optional.
- **Every kind of thing has its own colour** in every theme.
- **Where the navigation sits is a separate setting.** The default is the side.
- **A theme is a YAML file,** so people can make their own.

### Where a button stands

- **A button stands next to what it acts on,** or directly below it, and never at the far edge of a wide panel. On a screen of 2560 px, "Arrange" was 2000 px from the title of its page, and nobody looks there. The rule and its exceptions are [in the design](../design/README.md#rules).
- **A text takes the width that it needs,** up to a readable measure, and a row isn't stretched to fill its panel.
- **The buttons of rows stand in one column,** so that they are found in one place.
- **The panels keep their widths.** A workspace can be arranged with maps, code and conversations, which use them.
- **A button that comes and goes stands after those that stay,** or below the text that changes. Else it would push them away from a press.

### What a theme file says

- **A fixed set of names, by purpose and not by component,** for colours, type, spacing and shapes, so that tools can use them too. They are in [the theme file](../design/README.md#the-theme-file).
- **Fills and the text on them come in pairs,** so it's clear which text may lie on which background. A test computes the contrast of all of these pairs.
- **Values are checked strictly, so a theme can't load a file or add other CSS.**
- **Bars and lines have `measure` and six colours for groups.** Why is in [0028](0028-shape-of-blocks.md).

### How it reaches a tool

- **Every value becomes one CSS variable.** Its name is the path in the file, with `--flab-` in front.
- **Flab sends a whole theme over the tool's message port:** the variables, and the typefaces as bytes. So a tool needs no network for them, and a change needs no reload.
- **The isolation of tools, their policy and their headers stay as they were.**
- **Flab ships six typefaces,** all under the SIL Open Font License.

## Alternatives

| Option | Why not |
| --- | --- |
| **Layouts and themes** | |
| One layout for everything | It would suit one kind of work and hinder the others |
| A style for each workspace | Flab would feel like six programs |
| Themes that also fix the navigation | Switching between light and dark would move the menu |
| **Buttons** | |
| All at the right edge, where they never move | Too far from their words on a wide screen |
| A narrow page in the middle | Code, maps and conversations need the width |
| **Names** | |
| Names of components, such as `--button-background` | Every new block would need new names in every theme, and tools couldn't use them |
| Names without `--flab-` | Shorter, but `--text` or `--panel` is easily taken by a tool's own CSS or its framework |
| **Typefaces** | |
| Serve the typefaces from each tool's own host | The browser keeps nothing between random hosts, so it would load them again for every tool. The core would need another route, inside the tool's own folder. |
| Put the typefaces into every tool | Each tool would carry the typefaces of all themes, and none of a theme that you made |
| Allow tools to load typefaces from the shell's host | It opens a hole in the policy |

## Consequences

- Every block has to look right in four themes and at phone width.
- Opening a viewer took 60 ms instead of 51 (median of 10, same computer, Chromium 161). Eight viewers used about 174 MB instead of 164. Scrolling a large diff didn't change. The way of measuring is that of [experiment 3](../experiments/0003-frames-speed-and-network.md).
- A theme weighs 100 to 280 KB, and every open tool gets a copy. If that matters with many tools, the letters outside basic Latin can be sent only when needed.
- **Open:** a kind from an extension has no colour in a theme yet. It's shown in quiet text.
- **Open:** the core still has to read theme files that people make. Today they are built into the shell.

## See also

[Prototypes and theme values](../design/README.md#theme-values) · [Extending Flab, themes](../extensions.md#themes) · [0014](0014-isolated-tools.md) · [0028](0028-shape-of-blocks.md)
