# 0102. A first start has no tour: empty places, one page to get ready, and a conversation that you start

**Accepted** on 25 December 2026. For [step 20](../plans/wave-5-living-in-it.md#step-20-first-start).

## Context

Step 20 wants somebody to get a finished run by following the screen. Before an engine is found and signed in, there is no model that could guide. After that, a model's guide can be wrong or slow. [Every way of working](0081-every-way-of-working.md) has to stay possible.

Tours that are pushed at people are skipped and don't make tasks better, help that people start themselves is finished more often, and most checklists aren't finished ([research](../research/first-start.md), with how good each source is).

## Decision

1. **No tour over the page,** no cards, no video in Flab.
2. **Every empty place says what belongs there and has one button** that fills it.
3. **One page, "Get ready",** without a model: engines, a folder, Git's name for you. Its rows check themselves, and a row has a button and a reason only if there is something to do. It can be left at any time, and is found again with the commands.
4. **A conversation is offered,** never started by itself, because the person may want something else first. Its button says what it will do, and puts a prompt of Flab's into the field, where you read it and send it. It reads first, asks once with choices from the repository, does one small thing in a private copy, and stops. Sent as written, the conversation is called "A look at" and the product's name; with other words, after its first words like any conversation. In the same way, setting something up can be asked of an agent: a new factory, a product's checks or something that starts by itself. That conversation works in your [Flab repository](0055-where-a-conversation-works.md#your-flab-repository).
5. **"First steps" on Today** are three or four rows that are ticked by what happened, and closed with one press.

## Settled while building

- **"Get ready" changes files only in two steps.** First it shows each file before and after, then it does exactly that. A change made meanwhile gives a new difference. In `settings.json` only the value that is set changes; every other byte stays, and a file that Flab can't read is left alone.
- **A link is followed before the plan,** so the plan names the file that really changes. A file that may not be written, and a link that leads to nothing, are refused. For Git's file, Flab holds the same lock as Git while it writes.
- **Only a person on Flab's page** asks for any of it. A program with the token and a tool get no.
- **A page can't open a folder dialog,** so there is a field for a path, and the core suggests folder names, and nothing else from the disk. A folder that doesn't answer in three seconds suggests nothing.
- **Git's name is the first row,** folded if Git has one. Until then, what would commit says so and leads there, so nobody meets that refusal.
- **Flab makes a Flab repository only in an empty or a new folder,** with one commit in your name. A folder with a commit is used as it is.
- **For a product, Flab reads** `justfile`, `Makefile`, `package.json`, `Cargo.toml` and the files of a CI as a hint, and suggests checks. Nothing from the folder runs, and Git fetches nothing that is missing there. If the folder's own Git settings name programs, such as a filter, the plan shows each command, because Git can run it once Flab works there. A folder without Git or without a commit gets the words for what to run.
- **Whether an engine answers** is tried only on a press: it starts, opens one session and ends. It works in an empty folder in Flab's data, because engines also read settings in the folders above, and anybody can write into the one for temporary files. The session is deleted again if the engine offers that over ACP. No model is asked, so it says nothing about a sign-in that has run out, and the row says so.
- **The factory that comes with Flab** is written into your Flab repository, in a commit that you see first: one worker with your product's checks, and then you accept or send back. It is called `first`, or `first-<product>` if `first` does something else.
- **"Get ready" never comes to the front by itself.** "First steps" on Today lead there, as do Runs without a product, Settings and the commands.
- **"First steps"** have three rows: a product, a conversation and a run that succeeded. Closing them, or ticking them all, is kept in Flab's data folder, so it holds in every browser.
- **What is stored** is only yours ([0101](0101-shared-and-yours.md)): what each engine said last, and that "First steps" are closed.

## Alternatives

| Option | Why not |
| --- | --- |
| A wizard with steps | One path for everybody, and clicked through without being read |
| Only the conversation | Nothing to show before a sign-in, which is where people get stuck |
| Only empty places | Nobody finds what a factory and a run are for |
| An interface that a model generates for the start | Slow, different each time, and nobody can help with it or test it |
| A demo project for everybody | It isn't theirs, and it can stay mixed with real things. It may come later for those who have no repository. |

## Consequences

- What is built first helps people who use Flab already: the empty places and the button.
- The prompt is part of Flab and has to be measured with real models, again when it changes.
- Flab can't know whether a first conversation was any good. We watch people, as step 20 says.
- The first run of a factory is the last of the "First steps", after a result that the person can keep.
- There is no example repository at first. Whether one is worth its upkeep is open, and so is which factory comes with Flab.

## See also

[0055](0055-where-a-conversation-works.md) · [0028](0028-shape-of-blocks.md#a-block-in-an-answer-is-text) · [0101](0101-shared-and-yours.md)
