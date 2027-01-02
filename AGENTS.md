# Working on Flab

- **Never stop a process you didn't start.** Don't use `pkill`, `killall`, `kill -1` or process-group kills in code, tests, scripts or commands. Flab stops only its own direct child, through the handle it got when starting it.
- **No crash or kill tests on someone's machine.** They run only in a disposable container with its own process space, and are planned for V3.
- Never switch off a protection to see whether a test notices.
- Tests use the fake model and temporary home folders. They never touch the user's own OpenCode data.
- `just lint` and `just test` must pass. `just hooks` checks the formatting before each commit and merge.
- Don't design around small token costs, and don't show them to people. Choose what gives the better result ([principle 8](README.md#principles)). Do limit what can repeat without an end.

## Where things are written

| When | Write it in |
| --- | --- |
| You're about to build a step | Read its page in `docs/plans/`. Settle its open points in the design docs first. |
| A choice is expensive to undo, or isn't the obvious one | The record of its topic in `docs/decisions/`, changed. A new one only [if there is none](docs/decisions/README.md#changing-or-adding-one) |
| You tried or measured something, also when it failed | A new record in `docs/experiments/` |
| You studied another project or a standard | A page in `docs/research/`, with sources and date |
| The design changed | The document that describes it, in the same commit |
| A step is finished | `docs/plan.md` |

Before proposing something new, look in `docs/research/earlier-design.md` and `docs/decisions/`. It may have been explored already.

These documents are public. Keep out private names, hosts, local paths and details of anyone's own setup.
