# 0103. A repository is an address that you ask by, and not something that you set up

**Accepted** on 25 December 2026. Built, with the automations that are read or declared: [step 29](../plans/wave-4-work-everywhere.md#step-29-repositories-and-automations).

## Context

"What is going on in this repository?" has no answer in Flab. Tickets name a repository, agents on Forkline name one, and a run or a conversation names a product. Somebody with twenty repositories would have to write twenty products before they see anything.

Other tools begin with a repository: [Forkline](https://forkline.dev/docs/repositories) has its settings, secrets and rules there. In Flab, what is correct and what starts by itself belong to a product ([0021](0021-triggers-in-products.md)).

## Decision

**A repository has no file and no settings of its own in Flab.** It is an address, and everything that has it can be asked for by it: tickets, pull requests, work items, conversations, runs, agents and automations. Checks, the factory and automations stay on the product.

**The form of an address** is the one that `product.yaml` has already: `github.com/acme/shop`.

| | |
| --- | --- |
| Parts | The host, with its port if the address has one, and the whole path. There can be more than two names in the path. |
| Left out | `https://`, a user name, `.git`, a slash at the end |
| From SSH | `git@github.com:acme/shop.git` is `github.com/acme/shop`. The port of SSH is left out, because it isn't the one of the page. |
| Compared | Without a difference between capital and small letters, and shown as it was written |
| **Without a host** | It isn't an address. `acme/shop` alone is unknown, and Flab never adds a host by itself. |

**Two addresses are two repositories,** also a fork, a mirror, and one that was renamed. A product that names both joins them.

**The product's own list counts, and not the remote of your checkout.** A remote can have a name that only your SSH settings know. It is read to suggest an address when you make a product, and to fetch.

**This isn't a link because names match** ([the model](../model.md#rules)). An address with its host says which one it is, as for tickets ([0032](0032-work-items-in-files.md#what-it-was-made-from)).

**You choose a repository where you choose a product,** at the top. The list has what Flab knows already from products and connections. The page is a workspace of Flab's own, made of ordinary panels that follow `workspace.repository`. It says what it can't see. **With one repository there is no choice, and nobody sees the word.**

## Where a thing gets its address

One function in the core reads an address, and the page compares only what the core gave it.

| Thing | Its repository |
| --- | --- |
| Ticket, pull request | The address of its own page, up to the name that the tracker calls its container. A tracker without such a page says none. |
| Work item | That of the ticket it was made from, and those of its product |
| Run | Those of its product. A [check from elsewhere](0008-one-runner-per-run.md) is where the pull request is, and not in the fork that has the branch. |
| Conversation | That of the product's folder it works in |
| Agent elsewhere | What its connector says, with the host. Nothing without one. |

- **An address with a password or a token is refused.** `product.yaml` with one is a mistake, and the message doesn't repeat it.
- **The list asks nobody.** It has what products and work items name, and what connections have shown when they were asked anyway. Flab keeps those addresses for 30 days, in its data folder, and lists them only while the connection may run.
- **A page of yours** is the same three panels as a file. Flab copies its text, and you save it: nothing writes into your Flab repository for you.

## Alternatives

| Option | Why not |
| --- | --- |
| A file for each repository, with settings | Two places for checks and automations, and nobody knows which one counts |
| Only through a product | Twenty files before you see anything, and a pull request in a repository without a product is nowhere |
| Group by name, such as `shop` | Two systems can have the same name |
| Take a missing host for GitHub | It would be a guess, and wrong for somebody with a server of their own |
| Follow a renaming by asking the host | It needs a request for each address, and an old name can be given to somebody else |

## Consequences

- **Expensive to undo:** the form. It gets into files, links and panels.
- Every connector has to say the host. Forkline's agents come with `acme/shop` only, though its API has the provider and the address of a repository. So its connector changes first.
- A host that has `Shop` and `shop` as two repositories would show them as one. We know of none.
- A repository that has no remote has no address. It is seen through its product.
- "Check it here" needs a product, because only a product has checks.
- Several repositories in one product [aren't solved by this](../plans/wave-4-work-everywhere.md#open-several-repositories-in-one-product).

## See also

[0021](0021-triggers-in-products.md) · [0089](0089-dashboards-are-configured.md) · [0099](0099-a-workspace-is-a-file.md) · [0104](0104-a-goal-and-its-notes.md)
