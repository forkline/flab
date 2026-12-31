# 110. Why did a panel lose its name on the way into the file?

31 December 2026 · Chromium 161 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test that makes a dashboard in the page alone](../../ui/tests/core/new-workspace.spec.ts), on a branch that changes only another test. After “Save to the file” and a reload, the panel “External requests” didn't come in 20 seconds. Did the panel stay away?

**Short answer:** no. It was there, headed “external-requests”. “Save to the file” wrote a panel that was made in the page without its title. Flab was at fault, and not only now and then: the file was wrong in every run.

## Setup

- The page of the failed test as it was 20 seconds later.
- The file that the test saves.
- The test with one step more: before the last reload it waits until the panel has its new name.

## Result

- The page had the panel with all its tickets. Its name was the `id` of the panel, which Flab takes if a panel has no title.
- `workspaces/requests.yaml` had no `title` for the panel. It had none either in runs that passed.
- A panel made in the page says its title in its own part, which Flab keeps beside your arrangement. The arrangement says none. “Save to the file” took that for a title that was taken away, and took it out of the panel's part.
- A copy of a workspace with such a panel, not yet saved, lost the title in the same way.
- The test passed mostly because Flab shows a tool as it last built it until it has built it anew. Right after the reload, that was usually still the build with the old name. With the new one waited for, the same line fails as on GitHub.
- A person saw the panel change its name after saving, and so does everybody who gets the file.
- It is as old as the first commit here, so the release candidates have it.

## What follows

- A panel without code keeps the title that its own part says, unless the arrangement says another one. A panel of a tool with a folder is written as before.
- Once the file has the panel, what the file says counts, also that it has no title.
- The rest of such a part was looked at, and goes into the file as it should: the query, what it shows, selects and reads, the kinds and sources of its inputs, what can be set and its value, its height and `when_empty`. A test says so.
- The test now reads the title in the saved file, and no longer passes by luck.
- Flab can't give a file its lost title back, and the page can't rename a panel. Write `title: External requests` into the panel's part of the file, under its `id`. The page shows it then, and `flab check` accepts it. Commit the file as you would any change of yours.

## Repeat it

`cargo test --package flab-core tools::workspaces::save` and `pnpm exec playwright test tests/core/new-workspace.spec.ts -g "file calls|from .New workspace"`, with and without the change in `save.rs`.

**Not tested:** WebKit, where the file is written by the same code. Flab's window.
