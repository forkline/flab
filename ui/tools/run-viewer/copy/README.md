# Your copy of Flab's run viewer

It works as it is. To change it, you need Node and pnpm:

1. Run `pnpm install` in this folder.
2. Change something in `src/`.
3. Run `pnpm build`. It writes `dist/`, and Flab shows the new page. `pnpm dev` does that each time you save.
4. Commit `src/` and `dist/` together.

| Folder       | What it is                                                             |
| ------------ | ---------------------------------------------------------------------- |
| `src/`       | The tool, written with Svelte                                          |
| `flab-tool/` | Flab's library `@forkline/flab-tool`, as it was when you made the copy |
| `dist/`      | The built page. Only this and `extension.yaml` are what Flab reads.    |

"Extending Flab" in Flab's documents says what a tool can do. "Back to the original" in the Tools workspace removes this folder with a commit.
