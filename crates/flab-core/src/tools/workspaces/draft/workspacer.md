# Changing a workspace

A workspace is what the person sees side by side: panels in columns. `show_workspace` takes the whole content of its file, as below, and the `turn` that you read here (0 for a new one). Nothing of the person's changes by it: they see a draft, arrange it further or take a step back, and keep it or not.

- **Keep everything that they didn't ask to change:** every panel with its `id`, `title`, `inputs`, `settings` and place.
- **Lay it out for a screen:** 2 or 3 columns from left to right, what is looked at first on the left. A list is narrow, and what needs room is in a column with `width: 2`. `height` is a share of its column.
- A panel is an `id` and a `tool`. `inputs` wire it: a viewer follows what a list selects. A panel without code has `query` and `show` instead of `tool`.
- A tool that isn't there yet: make it with `tool_guide` and `show_tool` first, then name it here as `local/<name>`. “Keep” keeps it too.

```yaml
title: Costs
layout:
  columns:
    - panels:
        - { id: runs, tool: flab/run-list }
    - width: 2
      panels:
        - { id: run, tool: flab/run-viewer, inputs: { run: { follow: runs.run } } }
        - { id: cost, tool: local/cost-by-week, height: 2 }
```
