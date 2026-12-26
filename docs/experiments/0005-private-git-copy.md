# 5. Which kind of Git copy leaves your repository alone?

23 December 2026 · Git 2.56.1 · Led to [0008](../decisions/0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result)

## Question

Each run needs its own working copy, quickly and without a full clone. Which kind keeps an agent's Git commands away from your repository?

## Result

| | What it copies | What an agent can change in your repository |
| --- | --- | --- |
| `git worktree add` in your repository | Only the files | Its stash, branches and configuration. `git stash` in the copy changed the user's own stash. |
| Bare `git clone --shared` without a remote, and a worktree from that | The files and a small private repository. Objects are borrowed. | Nothing. Stashes, new branches and deleted branches stayed in the private clone. |
| Full clone | Everything | Nothing |

An earlier finding adds another reason to avoid linked worktrees. `git worktree add --relative-paths` in Git 2.56.1 turns on an extension in the original repository that Git 2.47.3 can't read, even after the worktree is removed. See [The earlier design](../research/earlier-design.md).

## What follows

- Each run gets `repo.git/`, a private repository that borrows your objects, and `worktree/`.
- The result comes back as one new branch. Nothing else in your repository changes.
- The private copy needs your objects. If you delete the starting commit and Git cleans it up, the copy breaks.

**Not tested:** speed, Git LFS, submodules and very large repositories.

## Repeat it

See the tests `the_result_is_a_new_branch_and_nothing_else_changes` and `a_branch_that_exists_is_left_alone` in `crates/lab-runner/tests/runner/run.rs`.
