# 0021. A product says when, a factory says how

**Accepted** on 23 December 2026. Since 25 December 2026 it also says what holds for automations that aren't of a product. Of your own, the button and its time are built ([part 5 of step 28](../plans/wave-4-work-everywhere.md#5-your-own-end-of-the-day), [part 2 of step 29](../plans/wave-4-work-everywhere.md#2-a-time-for-your-own-skill)). So is the list of what starts by itself, with those that live elsewhere and the declared ones ([part 3](../plans/wave-4-work-everywhere.md#3-automations-and-what-they-left)). Automations of a product aren't built.

## Context

If a factory contains its own triggers, copying it or testing a new version can start work by accident. It also ties the factory to one product.

Other work starts by itself too, and not in Flab: a routine on Forkline, a scheduled task in Claude's cloud. And somebody can want their own end of the day at half past five, which has nothing to do with a product.

## Decision

### An automation of a product

The rule is for these.

- Automations are part of `product.yaml`, together with the repositories, the checks and the default factory.
- A product pins a factory to an exact commit: `factory: feature@4f1c2ab`.
- A version is the content of the factory's folder at a Git commit. A run records it, and edits only affect new runs.
- Automations are off until someone turns them on, on the Flab that should run them.
- Schedules name a time zone, and every automation says what happens when runs overlap.

They come with V3, because they need somewhere that is always on.

### One that lives elsewhere

- **It belongs to the system that starts it.** Flab shows it, with a link to it. It never copies one, and never starts, pauses or changes one. So nothing starts twice.
- If a connection can read them, Flab shows them as they are. **If nobody can, you can declare one** in `product.yaml`:

```yaml
automations:
  - elsewhere: https://ci.example.com/schedules/deps
    title: Update dependencies
    starts: Mondays at 6
    branches: deps/    # optional: whose pull requests to count
```

- A declared one is a line of text, and starts nothing. Flab says "Declared", and that its starts are "Not seen". `elsewhere` is an `https` address without a sign-in or a secret in it, because it is shared.

### One list, which says no more than its sources

One tool, on the page of a repository and, when there is something, in Runs, lists your own, those that connections give and the declared ones. Each is a `flab/automation`.

- **A start that ended isn't a success.** A row says what was left, nothing, failed or didn't start, only if the source says it, and else the source's own word.
- **What became of a pull request is what the Git host says,** through a connection that shows it. Without one, Flab says that it doesn't know.
- **Pull requests from a declared one's branches are counted,** and "may include other work", because anybody can name a branch so. Those of a fork don't count.
- **A repository page shows only what a source puts into it,** and says how many name no repository.
- **Nobody looks, nothing is asked** ([0070](0070-providers-and-connections.md)). A connection is asked at most every 5 minutes, at most 100 automations each.
- A tool that isn't Flab's gets the names, times and outcomes, and no address, reason or note.

### One of your own

- **It starts a conversation with a message, when you finish for the day.** Its name is `eod`, such as the skill `/eod`: you run it before you close your laptop or stop Flab. It needs no product and no factory.
- **One press from any workspace,** as `eod` in Commands or `flab eod` in a terminal, once a day. Flab follows it to its end and says "Don't close your laptop yet", what it asks, and then "Done" or why it failed. **Done means that the engine finished:** its turn ended with an answer, nothing is asked and nothing of it works. It says nothing about how good the work is. Flab also says how many other runs and conversations still work, because they pause when the computer sleeps. With an engine that can't be asked whether its agents still work, Flab says that the engine has answered and that it can't tell, rather than "Working" or "Done".
- **Leaving without it.** On Ctrl+C in the terminal where Flab runs (`flab` or `flab serve`), on a day with work in Flab, Flab asks whether to run it first. A second Ctrl+C stops at once. [Flab's window](0108-the-desktop-app.md) asks the same when the last one closes and Flab ends with it, and closing it again stops at once. It asks nothing without a terminal or a window, or on SIGTERM. Flab can't ask when the lid closes, so the next day Today has one line that the last day ended without it, until you dismiss it. It stands, like a start of today that came to nothing, in a band of Flab's own above the panels of Today, and never in a panel that somebody can close.
- **Flab never keeps the computer awake,** and changes no setting of it.
- **A time is an extra,** such as 17:30 on workdays, and only works while the computer is awake and Flab runs. What follows is about that.
- It runs on your computer while Flab does. If it couldn't start, it says so, and never catches up by itself. Up to 30 minutes late counts.
- It starts once a day at most, and not while the one before still works or waits for you.
- **What a person would have to decide, it doesn't decide.** If the repository starts something else by itself than when you set the time, or the engine asks less than it did then, it doesn't start at its time, and "Needs you" says why.
- The record says that `flab` started it, with the automation and who set it. Its message never looks as if you had just typed it.
- It has no more rights than the same conversation begun by hand, and what it asks waits for you.
- **Its message goes to an engine with your rights.** So only a person on Flab's page can write it: no tool, no agent, and no program with Flab's token. It is run by a press on that page, or by `flab eod` or the yes to `flab serve` in your terminal, or to Flab's window. A command may start any conversation already, so this gives it nothing more. It is refused inside of a tool and of a run or conversation, as `flab talk` is. Flab's form shows the message, the engine, the product and the place, and exactly that is sent.
- One press makes one conversation, and the start is written down before it happens.

### Who has which

By the rule of [0101](0101-shared-and-yours.md): those of a product and the declared ones are **shared**. Whether one is on is **only yours**, for each computer. One of your own is **only yours**, in Flab's data folder.

## Alternatives

| Option | Why not |
| --- | --- |
| Triggers in the factory, like Forkline routines and the Open Factory Spec | One factory couldn't serve many products, and trying a new version could trigger it. |
| Always use the newest version | A change would affect every product at once, and runs couldn't be compared. |
| Your own ones in `product.yaml` too | Your colleagues would get your end of the day, and it would need a product |
| Turn a routine elsewhere into one of Flab's | Each format loses something, and both could start |
| Flab starts and pauses those elsewhere | One press on their own page does it, and Flab would need the right to |

## Consequences

- Promoting or rolling back a factory is one changed line.
- A pinned commit may need checks that the product doesn't define. Flab checks that before a run starts.
- An older Flab refuses a `product.yaml` with a declared automation, because it knows no such field.
- What a declared one says can be wrong. Nobody checks it.
- A connection that gives automations asks for a yes once again, because the question now says so.
- The list is only as good as what each service says. One that keeps its starts for some days shows only those days.

## See also

[Factories, products say when](../factories.md#products-say-when)
