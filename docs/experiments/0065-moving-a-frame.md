# 65. Can a panel move without loading its tool again?

25 December 2026 · Chromium 161 from Playwright 1.66.1, without a window · For [0099](../decisions/0099-a-workspace-is-a-file.md)

## Question

A tool is in a frame ([0014](../decisions/0014-isolated-tools.md)). Somebody who drags a panel must not lose what the tool had open. Which ways of moving a frame keep it as it is? And does `Tab` then go through the panels in the order that one sees?

## Setup

A page with three boxes in a grid. Each has a button and a frame with `sandbox="allow-scripts"` on a host of its own. The third box is moved in different ways, each on a fresh page, and its frame counts how often it loads.

## Result

| How it moves | Loads |
| --- | --- |
| It doesn't | 1 |
| `insertBefore` in the same parent | **2** |
| `append` to another parent | **2** |
| `moveBefore` in the same parent, or to another one | 1 |
| Only its place in the grid, by CSS | 1 |
| `display: none` and back | 1 |

- **Svelte moves the parts of a list with `insertBefore`.** So a list of panels that changes its order loads their tools again.
- **After a move by CSS, `Tab` still goes in the old order.** With `reading-flow: source-order` on the grid and `reading-order` on each box, it went in the new one, through the buttons and the frames.

## What follows

Panels stay where they are in the page's tree, and in the order in which they were opened. CSS gives each one its place, and `reading-order` its turn. That also works for tabs, which are only hidden.

`moveBefore` would work too, but Svelte wouldn't know of it.

## Repeat it

Make such a page, count a message that each frame sends when it loads, and compare the six ways.

Not tested: Firefox, Safari, a screen reader, and what the state in a real tool does.
