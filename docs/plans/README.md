# Detailed plans for V1

[The plan](../plan.md) says what V1 is and in which order we build it. These pages say how each step is built. A step is ready to start when its open points are settled in the design docs.

| Wave | Steps |
| --- | --- |
| [1. Foundations](wave-1-foundations.md) | Core, themes and shell, blocks |
| [2. A real run on screen](wave-2-real-run.md) | Join, current ACP, first real task |
| [3. Extensions](wave-3-extensions.md) | Loading, working together, commands, panels, operations for agents, Tools |
| [4. The working day](wave-4-the-working-day.md) | Conversation, work items, notes, Today, Runs and Factories, arranging, blocks in answers |
| [4, second half. Work everywhere](wave-4-work-everywhere.md) | A foreman and its goal, repositories and automations |
| [5. Living in it](wave-5-living-in-it.md) | Recovery screen, first start, extensions, sharing |
| [The conversation window](conversation-window.md) | What one sees of a conversation and of Work in each state, and why nothing more |
| [Making by talking, live](live-making.md) | Comes after 0.1.0-rc.4: a conversation beside what it makes, in Tools and in any workspace, and then a queue of what needs you. Built in part, and [its table](live-making.md#the-parts) says which |
| [A workspace like T3 Code's, and harnesses in depth](workspace-and-harnesses.md) | What a day in T3 Code offers, in Flab, with Claude Code and OpenCode in equal depth. Most of it is built, and it is now compared with T3 Code, round by round |

**Formats marked "proposed" aren't decided.** They are here so that a step starts from something concrete. Whoever builds the step settles them, and writes the result into the design docs before the code.

## Rules for every step

1. Read [AGENTS.md](../../AGENTS.md). Nothing stops a process that Flab didn't start.
2. Work on a branch of its own. In a worktree, build into that worktree's own `target/`. Set `CARGO_TARGET_DIR` if your environment points it somewhere else.
3. Tests use the fake model, temporary folders and free ports.
4. `just lint`, `just test`, and for the interface `pnpm lint`, `pnpm typecheck` and `pnpm test` in `ui/`.
5. Someone other than the author reviews it.
6. Update the design docs, the plan, and a decision or experiment record when there is something to record.
