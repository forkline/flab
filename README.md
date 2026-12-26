# Flab

The factory lab for your agents.

## Vision

Flab is an open-source, extensible, local-first engineering environment for exploring, understanding, designing and improving software products and the factories that build them.

A workbench for research and experimentation, and a control plane for autonomous software production.

## Install

Flab runs on Linux for now, with x86-64 or arm64 and glibc, such as Debian, Ubuntu or Fedora. It needs Node 22.15 or newer, Git and `ca-certificates`.

```sh
npm install -g @forkline/flab
flab serve
```

Then run `flab open` in a second terminal. pnpm and Bun work too, and `npx @forkline/flab serve` runs it without installing. A program that manages Flab, such as systemd, should start `flab` itself: `npx` doesn't pass a signal on to it.

Alpine, macOS and Windows don't work yet. On Windows you can use it in WSL. [Upgrading and removing](docs/uninstall.md) says where everything is kept.

## Principles

1. **Flab is a tool for making your own tools.** Anyone can create what they need for their daily software work, combine it with tools from others and arrange it into their own workspace.
2. **Products and factories are the two main things in Flab.** Work items, sessions and runs belong to them.
3. **The workbench and the control plane form one loop.** Experiment on the workbench, promote what works to the control plane, and turn its failures into new experiments.
4. **Flab runs factories itself.** External factories are optional integrations.
5. **Local-first means your hardware, your data and no account required.** The same Flab runs on a laptop or on a server you own, so production can continue when the laptop closes.
6. **One engineer first, teams later.** Definitions live in Git from day one, so they can be shared.
7. **Flab connects to code editors, issue trackers and Git hosts.** It doesn't replace them, and it isn't a hosted service.
8. **A better result is worth more than a few tokens.** People who use Flab spend millions of them. So a feature isn't left out, made smaller or switched off to save a few thousand, and Flab doesn't warn about small costs. What counts is what grows without an end, such as a loop or many agents at once.

## Documentation

| | |
| --- | --- |
| **How Flab works** | [Architecture](docs/architecture.md) · [Shared model](docs/model.md) · [Factories](docs/factories.md) · [Notes of a product](docs/factories.md#notes-of-a-product) · [Extending Flab](docs/extensions.md) · [Make a connector](docs/connectors.md) · [Upgrading and removing](docs/uninstall.md) · [Releasing](docs/releasing.md) · [Blocks](docs/blocks.md) · [Tech stack](docs/stack.md) |
| **How it looks** | [Design](docs/design/README.md): prototypes, themes and rules |
| **What we're building** | [Plan](docs/plan.md) and the [detailed plans](docs/plans/README.md) for V1 |
| **Why it is this way** | [Decisions](docs/decisions/README.md) |
| **What we tried** | [Experiments](docs/experiments/README.md) |
| **What we learned from others** | [Research](docs/research/README.md) |

Working on Flab? Start with [AGENTS.md](AGENTS.md).
