# 0070. Tools ask for a kind of thing, connections answer, and a board is a block

**Accepted** on 24 December 2026. The board, the tickets tool and connections to GitHub and Forgejo are built. Changing tickets, news without asking, other kinds such as a calendar, and an agent that is asked each time are not.

## Context

You want to see how your tickets are doing, chosen by a filter, on a board that you can shape. They are on GitHub at first, where its command line `gh` is often signed in already, and may be somewhere else later. Boards use fields of their own, and the stage of a ticket shouldn't be guessed ([what other tools do](../research/precedents.md#attention-and-supervision)). A board with GitHub inside it would need a copy of the tool for a second tracker, and Today and the map of agents would each have to know GitHub too.

Panels already say what they show with a query for a kind ([0035](0035-one-file-for-a-tool.md)), and every reference has a `connection`.

## Decision

### The kind is all that both sides know

A tool asks for `flab/ticket`. A provider gives `flab/ticket`. Neither knows the other.

| Part | What it is | Where |
| --- | --- | --- |
| **Shared kind** | The fields of a ticket, and what each means. Nothing of one tracker. | In Flab |
| **Provider** | An extension that says "I can give these kinds": a connector | In Flab, or `connectors/<name>/` in your Flab repository |
| **Connection** | One provider, set up once: a name, its settings and its filter. Never a secret. | `connections/<name>.yaml` in your Flab repository, and values of your own on top, in Flab's data folder ([0101](0101-shared-and-yours.md)) |
| **Core** | Asks all connections at once, checks and merges the answers | In Flab |
| **Tool** | Shows what comes | Anywhere |

**The provider does the translation,** and Flab runs no code of a provider inside its own process. It is a command that prints tickets, or TypeScript or WebAssembly in a locked process ([0072](0072-what-an-extension-is-made-of.md), [0075](0075-where-typescript-runs.md)).

**The filter belongs to the connection,** in the words of its tracker, such as `is:open assignee:@me label:bug`. On top, a panel can use what all tickets have: state, person, label, container. For another filter side by side, make another connection. What of a connection is shared and what is yours, and two accounts of one tracker, are in [0101](0101-shared-and-yours.md).

**A tool that finds no connection says what it needs.** Flab knows the kinds that a tool reads, and which providers give them, so it offers to set one up instead of showing an empty board.

### The format

A provider prints one JSON object on each line: a ticket, how many there are, a note on what isn't there, or a problem with what to do. With one line for each, a broken ticket is one broken line, the first ones are there before the last, and `jq -c` or any language can print them. The format was settled against what both GitHub and Forgejo can give. It is described in [Make a connector](../connectors.md#what-a-ticket-has) and in [the lines of the contract](../extensions.md#the-lines-of-the-contract), with [its limits](../connectors.md#limits-of-tickets).

- **A ticket has few fields that everybody has.** What only one tracker has goes into `more`, under the provider's name. What is missing is unknown, and never guessed.
- **Flab checks each answer.** A ticket that doesn't fit is left out, and below the panel Flab says how many and which field is wrong. A field that Flab doesn't know is ignored, so that a provider for a newer Flab still works, and `flab check` says it.
- **The texts come from strangers.** Flab replaces characters that a terminal or a page could obey, such as Escape or those that turn the direction of a text, with `�`. An address that isn't `http` or `https` doesn't fit. Nothing of a ticket is ever HTML, a path or a part of a command.
- **The same ticket from two connections is shown once,** because the address is the same. The first connection by name keeps it. A panel that asks for one connection gets all that this one has.
- **A work item from a ticket** has `{kind: flab/ticket, id, url}` as its source ([0032](0032-work-items-in-files.md)). The address tells it apart from the same id on another server, so the source needs no connection. An item from when the board had GitHub inside has the kind `tickets/ticket` and the same address, and is found by it.

### Asking, and what you see

- **One broken connection doesn't empty the board.** Below each tool that shows tickets, Flab itself has a line for each connection: how many there are, how old they are, or why there are none and what to do. The line isn't part of the tool, so no tool can leave it out, and it can have the button that allows the connection.
- **A question is asked once.** If three panels want the same, the provider runs once. Flab keeps the answer in memory while somebody looks, and doesn't save it. If asking again fails, the older answer stays, with its age and the reason.
- **Looking is a request.** Only a page that shows such a tool lets a provider run. So nothing runs when no page is open, and a page that is gone needs no goodbye. A command that still runs when its answer is forgotten is ended, through the handle that started it.

### Who can do what

| | A person on Flab's page | A tool | Another program, with the token | An agent |
| --- | --- | --- | --- | --- |
| Read tickets | Yes | With `reads: [flab/ticket]` | Yes | No |
| See the connections, their commands and problems | Yes | No | Yes | No |
| Allow a connection | Yes | No | No | No |
| Take that back | Yes | No | Yes | No |
| Add or change a connection | Yes | No | No | No |

- **A tool sees no command.** It has `reads: [flab/ticket]`, and can't ask GitHub for anything else. Of a connection it gets the name, the title, how many tickets there are, and one word for its state. The reason for a failure is only in Flab's own line, because it can say something about this computer.
- **One reason a tool does get:** a program that the connector starts is missing or not signed in. Without it, a list such as Today could only say that Flab couldn't ask. The words are the program's name and the connector's own text under `runs`, never what the program printed. The page of connections says the same for a missing program.
- **A command is allowed for each connection,** as for a tool ([0016](0016-named-commands.md)). Whoever sets the connection up on Flab's page allows it by that. An agent in the repository can write the file too, and then the command has to be allowed before it runs. The yes stands for the name of the connection, the provider and where it is from, and the words of the command with the settings in them. If one of them changes and you didn't change it on the page, Flab asks again and shows the difference. A script that changes asks nothing ([0075](0075-where-typescript-runs.md#what-needs-a-yes)).
- **Code in the locked process needs a yes** when it can do more than read the servers it names, such as with a token or a program ([0075](0075-where-typescript-runs.md)). With values of your own, see [0101](0101-shared-and-yours.md).
- **In a command, a setting is one value in one word.** It can't add a word, it has no line breaks, and one that begins with a dash is refused where the program could take it for an option. What the tracker does with it is up to the provider, which hands it on as a value too.

### Tokens

The sign-in stays where it is, such as in `gh`. Where a tracker's command line gives nothing to another program, as `fj` of Forgejo, the person makes a token that can only read.

- The token is in a file outside of the Flab repository, and the connection names only that file, on the person's own side ([0101](0101-shared-and-yours.md)). Whether it is outside isn't checked. The form says it.
- **Flab reads the file and adds the token to the requests. The provider's code never sees it** ([0075](0075-where-typescript-runs.md)). A command is not locked in, so it can read any file that you can.
- Flab never shows, logs or records the token. It is never in the arguments of a command, because other users of the computer can see those.
- A file that other users can read is refused, with how to repair it.
- The token goes only to the server of that connection, and only over `https` or to this computer, also after a redirect.
- Without a token, public repositories work.

### GitHub, Forgejo and others

**GitHub and Forgejo come with Flab,** written in TypeScript, and need no folder. GitHub needs `gh`. A folder with the same name in your Flab repository goes before the one inside, and a new version of Flab asks only if one of them can get at more than you allowed. **Others, such as GitLab, are for the community,** so [how to write one](../connectors.md) is explained with an example, and `flab check` says what one gives.

**A pull request of a conversation is no connection.** To open one, and to read its checks and comments, Flab starts your `gh` itself, only at your press ([0055](0055-where-a-conversation-works.md#out-of-your-computer)). A connector only reads, and needs a connection that you set up and allow first. The repository is the one of the remote, so there is nothing to set up.

**The Forgejo provider asks Forgejo's own API,** and not its command line `fj`. Looked at on 24 December 2026, version 0.7.0:

- `fj` prints text for people, without an option for JSON. That text can change with every version.
- `fj issue search` looks in one repository. The API has [`GET /repos/issues/search`](https://codeberg.org/swagger.v1.json) for all of them, with filters such as `assigned`, `labels` and `state`.
- `fj` has no command for any other question, like `gh api`, and none that gives its token to another program.

**A board of 50 tickets needs 51 requests there,** and two more for each open pull request that would close one, because the pull requests of an issue are only in its history. So Flab asks every five minutes, and only the first 100 tickets say their pull requests ([experiment 35](../experiments/0035-what-a-board-costs-on-forgejo.md), not tested with a server of one's own, a private repository or a real token). [What each of the two gives](../connectors.md#what-github-and-forgejo-give) differs.

### A board is a block, and the tickets tool an example

| Part | What it knows |
| --- | --- |
| **[`board`](../blocks.md#each-block), a block** | Things in columns. Nothing about tickets. It works in a panel too: `show: { board: { columns: state } }`, so work items and runs get a board for free. |
| **Tickets, a tool that comes as an example** | What the columns mean |

**You choose what makes the columns:** a label with a prefix such as `status/`, the milestone, the person, the repository, the status of a GitHub Project, or progress. A ticket with two people or labels is in the column of the first, and the card names the others.

**Progress is worked out from facts, and each card says from which.** The first line that fits counts:

| Column | When |
| --- | --- |
| Done | The ticket is closed |
| Needs you | A run of Flab asks something or stopped half way, your review is wanted, or the checks of your pull request failed |
| In review | A pull request that isn't a draft would close it |
| In progress | A run of Flab works on it, or there is a draft |
| To do | None of these |

- Only open pull requests count. One that was closed or merged elsewhere says nothing about a ticket that is still open.
- Your review is wanted if you are asked by name. If only your team is asked, GitHub says who it is just to some sign-ins, so it doesn't count.
- "Needs you" follows the same rules on the board and on Today, and Today has more ([0019](0019-today.md)).
- A ticket can be followed by other tools, and can become one work item, so the card shows how its runs are doing.

**The first version only reads.** Moving a card, changing labels and closing would change the tracker. That comes later, each as an action that asks first ([step 22](../plans/wave-4-the-working-day.md#step-22-tickets)). Dragging is never the only way.

**What GitHub costs.** One request with `gh api graphql` brought 50 tickets with their pull requests, reviews and checks, took 2 seconds, and cost 7 of the 5,000 points of an hour, 4 without the names of who should review ([0089](0089-dashboards-are-configured.md) has what it costs with its facts). So Flab asks every minute for each 100 tickets: 500 tickets every minute would use 4,200 points, this way 840 at most.

- What you type is the value of one variable in a question that is a file of the connector, behind `is:issue` or `is:pr`. So it can't become an option, a file or another question. The filter has to be filled in, because an empty one would mean every ticket on GitHub.
- The status in a GitHub Project needs one more right than `gh` usually has, `read:project`. It is a second question, asked only if the connection says so, so the board also works without the right.

### An agent as a provider

It fits, because a provider is anything that gives things of the kind. But it isn't the usual way:

| Way | When |
| --- | --- |
| **An agent writes the provider,** once. After that it is ordinary code. | The usual way for a tracker that Flab doesn't know. Like asking for a tool ([0015](0015-three-ways-to-make-a-tool.md)). |
| **An agent is asked each time** (not built) | Only for what has no fields, such as "what did people ask me for in these mails". Never by itself every minute, but when you ask or at a time that you set. |

What an agent gives each time is marked as such, with its age and its cost. Each thing needs an address that you can open, or it is left out: a model can invent a ticket or forget one. The agent reads texts from strangers, so it gets no right to change anything.

### What comes later, with the same parts

None of this is built for tickets:

- **Changing things:** a provider says which actions it has, such as `close` or `comment`. A tool asks for the action, Flab asks you, and the connection of that ticket does it.
- **A program that keeps running** instead of a command, for news without asking. Only the way it is started changes, not the kind and not the tools.
- **Other kinds:** `flab/event` for a calendar, `flab/message` for a chat.

## Alternatives

| Option | Why not |
| --- | --- |
| **Tool and provider** | |
| A tool that can only show GitHub, or that names its provider | The next tracker would need another board. Each tool would need a setting for it, and couldn't show two at once. |
| Tools talk to connectors themselves | Each would repeat merging, waiting, mistakes and permissions |
| Each provider brings its own kind | A board for each of them again |
| A connector at once, for the first board | Its format wasn't designed, and reading works without one. It is what came next. |
| The provider's folder is copied into the Flab repository | A new version of Flab couldn't repair it |
| **Tickets and filters** | |
| Copy the tickets into Flab, or providers save them as shared records | Two truths about one ticket, and everything stays on the disk. Flab keeps only the link. |
| One language for filters, translated for each tracker | It would only have what all of them can do, and be wrong in ways that nobody sees |
| Only the columns of GitHub Projects | Many repositories don't have one, and it doesn't know about your runs |
| **How a provider talks** | |
| Flab as an MCP client, instead of the command line | It would need its own sign-in, and a server that changes the names of its operations would break the board |
| MCP servers as providers | They are made for models: names and answers differ between servers, and most give text. One can be behind a command. |
| One JSON document instead of lines | A provider would have to collect all pages first, and one mistake would lose every ticket |
| A second command for the text of one ticket | One more command to allow, and one more way to ask the tracker. The text costs GitHub nothing more in the same question. |
| **Token** | |
| The token in the connection, or in a store of Flab | The first ends up in Git. The second makes Flab responsible for a secret that it doesn't need to know. |
| The token in a variable of the environment | Every program that is started from there gets it, and `flab serve` would have to be started with it |

## Consequences

- Another tracker needs another provider that gives the same fields. The rest stays.
- The board is as old as its last look. It says when that was, and looks again while you see it. The browser tells a tool's frame whether you see it.
- Someone who isn't signed in gets what is wrong and what to do.
- A board with 500 and with 5,000 cards is drawn within one picture, with 100 cards in a column ([experiment 27](../experiments/0027-a-board-with-many-cards.md), not tested on a phone, a slower computer or with a hundred columns).

## Still open

- Whether progress is worked out in the core, so that every panel can use it, or stays in the tickets tool. It needs the runs too. Flab adds facts that only it knows, and no progress ([0089](0089-dashboards-are-configured.md)).
- **What happens when a kind changes.** If its author renames a field, tools that read it break, and nothing says so. This goes for kinds of tools as well, and has to be solved before people share extensions.

## See also

[Connect your tracker](../extensions.md#connect-your-tracker) · [Tickets on a board](../extensions.md#tickets-on-a-board) · [Step 22](../plans/wave-4-the-working-day.md#step-22-tickets) · [0099](0099-a-workspace-is-a-file.md) for a tool that needs room
