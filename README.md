# Flab

**Everyone hands you a software factory. Flab is the lab where you build your own.**

The factory lab for your agents. Local-first, open source, works with OpenCode and Claude Code.

![Flab with a panel that shows runs as crates in a small factory, with a machine for each stage, a worker and a truck. Then the same workspace without it, with a plain list of runs. Somebody writes “Show my runs as a factory floor”, and Claude Code writes the panel: “1 min 32 s later”. A card says what it may do, a preview shows it with the runs, and after “Keep it” it’s in the workspace. An answer to “Ship it?” there puts the crate on the truck.](docs/media/flab.gif)

Flab doesn’t come with that panel. Claude Code wrote it from that one sentence, and now it’s [yours](examples/tools/factory-floor-one-sentence).

<sub>**This really happened, and yours will look different.** We sent that sentence to Claude Code, with Sonnet, 11 times. It made a working panel each time, in one to two minutes and without corrections. The early ones were plainer, because our guide for agents was too. This is the best looking of the last three. You see what a tool may do, and a preview, before you keep it. With OpenCode and a model from our own provider, connected as OpenAI-compatible, of the last 6 tries 3 made a panel that worked at once, 1 after one press on “Ask the agent to fix it”, and 2 none that worked. In 9 earlier tries, 3 worked. We added checks, the button and words for the agent on the way, and we can’t say how other models do. In the film the runs are made up, the waiting is cut to a second, and the typing is a little faster than it was. The camera, the cursor and the captions were added afterwards.</sub>

Yes, we know what flab means. It’s the only flab in your stack: one file of 86 MB, no account and no telemetry. It starts in under 40 milliseconds and waits for you in 22 MB of memory.

<sub>Measured on a release build for Linux, on a Ryzen 9 5950X: from `flab serve` to a delivered page, ten times, and the memory after an idle minute without an open page. In that minute it made no connection to anywhere. Started through npm, it takes about 30 milliseconds more.</sub>

## What you can do with it

- **Make the tool that’s missing.** [A panel](docs/extensions.md#a-panel) is one short YAML file, [anything else](docs/extensions.md#your-first-tool) is a bit of TypeScript, and for both you can [ask an agent](docs/extensions.md#ask-an-agent) and look at a preview before you keep it.
- **Write your factory down.** [Which stages, who works, what is checked, and where a person decides](docs/factories.md), in one small file. Every run works in a private copy and leaves its result as a branch, so your checkout stays as it is.
- **See what needs you today.** [Today](docs/extensions.md#the-default-view) has the questions, reviews and stopped runs that wait for you, and what came out since you looked.
- **See who is working.** A map shows the agent that you talk to and the agents that it started. [Those on Forkline](docs/decisions/0084-forkline-on-the-map.md) can be on it too, if you use that.
- **Keep all of it in Git.** Tools, factories and [workspaces](docs/extensions.md#workspaces) are files in a repository of yours. You can read them, review them, take a change back and [give them away](docs/extensions.md#sharing).

This is a whole factory. A failed check sends the work back, and nothing ships before you say so:

```yaml
name: feature
limits: { cost: 10 USD, time: 2h, visits: 3 }
start: build
stages:
  build: { worker: builder, checks: [test, lint], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Ship it?, next: { ship: done, back: build } }
```

The two workers are Markdown files with a prompt. `flab check` reads all three and says what is wrong and where, and [here is one to copy](examples/factories/feature).

## Try it

```sh
npm install -g @forkline/flab
flab
```

Flab opens in a window of its own, signed in. “First steps” on Today take you from there to a first run. `flab .` in a project opens a window about that project. “Setup” leads you through the four things that Flab needs, “Settings” has all that you change later, and `flab desktop` or a button there puts Flab into your applications menu. For that you need Git, and OpenCode or Claude Code with your own sign-in. pnpm and Bun work too, and `npx @forkline/flab` runs it without installing.

The window uses your system’s WebKitGTK 4.1, 2.42 or later, which is in the package `libwebkit2gtk-4.1-0` on Debian and Ubuntu, `webkit2gtk4.1` on Fedora and `webkit2gtk-4.1` on Arch. Where it can’t start, and with `flab --browser`, Flab opens in your browser instead and says why. Some Ubuntu releases, such as 24.04, may not let its sandbox start, and then it is the browser too ([why](docs/decisions/0108-the-desktop-app.md#consequences)).

On a server or over SSH, `flab serve` runs it without a browser, and `flab open` prints a link to open it with.

It runs on Linux for now, with x86-64 or arm64 and glibc, such as Debian, Ubuntu or Fedora, and installing needs Node 22.15 or newer. Alpine and macOS don’t work yet. On Windows you can try it in WSL. A program that manages Flab, such as systemd, should start `flab` itself: `npx` doesn’t pass a signal on to it.

Rather [build it yourself](docs/releasing.md#build-it-yourself)? [Removing it](docs/uninstall.md) is short.

## Where it stands

Early: good enough to look at, too young to depend on.

- **What may break:** the format of factories and tools, and the library that tools use. What you write today may need a change tomorrow.
- **Where it’s tested:** Linux and Chromium. In Firefox tools are less isolated, and Flab says so. Nobody has tried macOS, and only a part of the Forkline connection has met the real Forkline.
- **What isn’t there yet:** comparing two factories on the same work, factories that work on a server while you sleep, safe access from your phone, and recovering a run by itself after a crash.

[The plan](docs/plan.md#where-we-are) says what is built, what is next and what hasn’t been tested.

## Questions

**Did you know that flab means…?**
Yes.

**Do I need Forkline for this?**
No. Forkline makes Flab, and you can connect the two, but Flab runs factories itself and asks for no account.

**What happens to my data?**
It stays in files on your computer. Flab listens only there and sends nothing home. Your engine talks to its model as it always did, and a connection that you add, such as GitHub, talks to that service.

**So I run code that an agent wrote?**
Yes, in a box. A tool gets a frame of its own, without your files and, in a recent Chromium, without the network. It says what it reads, and Flab asks you before it does something to a run. If it wants to run a command, you see that first, and a command that you allow can do what you can. The agents themselves are not in a box: their commands run with all rights of your account, also outside the private copy. A new conversation with Claude Code begins with full access, so nobody asks you first. Choose “Ask” beside the field once, and Flab remembers it for the next ones ([more](docs/security.md#what-is-trusted)).

**Why not stay in the terminal?**
Do. `flab run`, `flab talk` and `flab answer` work there. The page is for the day when six agents work and one of them has been waiting for you since lunch.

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
| **How Flab works** | [Architecture](docs/architecture.md) · [Security](docs/security.md) · [Shared model](docs/model.md) · [Factories](docs/factories.md) · [Notes of a product](docs/factories.md#notes-of-a-product) · [Extending Flab](docs/extensions.md) · [Make a connector](docs/connectors.md) · [Upgrading and removing](docs/uninstall.md) · [Releasing](docs/releasing.md) · [Blocks](docs/blocks.md) · [Tech stack](docs/stack.md) |
| **How it looks** | [Design](docs/design/README.md): prototypes, themes and rules |
| **What we're building** | [Plan](docs/plan.md) and the [detailed plans](docs/plans/README.md) for V1 |
| **Why it is this way** | [Decisions](docs/decisions/README.md) |
| **What we tried** | [Experiments](docs/experiments/README.md) |
| **What we learned from others** | [Research](docs/research/README.md) |

Working on Flab? Start with [AGENTS.md](AGENTS.md).

[MIT licence](LICENSE)
