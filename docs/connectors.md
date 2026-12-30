# Make a connector

A connector gets tickets from somewhere, such as a tracker, so that Flab's tools can show them. It is a folder in your Flab repository with an `extension.yaml`, a few lines of code and some recorded answers. Flab runs the code in a locked process: it has no files, no network and no token. It asks Flab for each request, and Flab only sends it to the servers that the folder names.

You write it in **TypeScript** (the usual choice: nothing to install) or in **Rust** (when you already have the code or the library in Rust; you install a toolchain and build a `.wasm` yourself). Both get the same things and are held to the same limits.

You need the `flab` program (in Flab's source, `just build` makes `target/release/flab`) and a Flab repository, which is a Git folder of your own (`git init`). Flab finds it through `{"flab_repository": "/path/to/your/flab"}` in `settings.json`, in Flab's data folder (`$FLAB_DATA_DIR`, or `~/.local/share/flab`), which only you may open (`chmod 700`). Or say it with `--in` below, which needs no data folder.

## Make it

```sh
flab new connector tasks                     # TypeScript
flab new connector tasks --language rust     # Rust
flab new connector tasks --in ~/my-flab      # another Flab repository
```

The name has only letters, digits, `-` and `_`. Flab writes `connectors/tasks/` and never writes over anything:

| File | What it is |
| --- | --- |
| `extension.yaml` | What it is, what a connection has to say, and which servers it talks to |
| `main.ts`, or `src/lib.rs` | The code |
| `recorded.json` | What the server answers, to test without it |
| `connector.d.ts`, `tsconfig.json` | TypeScript only: the types, and where an editor finds them |
| `main.wasm`, `built-from.sha256` | Rust only: what Flab runs, and what it was built from |
| `build.sh`, `Cargo.toml`, `flab-connector/` | Rust only: how to build it, and Flab's library, as a copy |

It passes the check at once. Run it after every change:

```sh
flab check connectors/tasks
```

```text
connectors/tasks, “one open issue”: 1 ticket (shop#7)
connectors/tasks, “no sign-in”: it says “The server wants a sign-in.”
Checked 1 connector. Everything is valid.
```

**In Rust, build after every change of the code.** Flab runs `main.wasm` as it is and builds nothing, and the check fails if the code has changed since. Once, install [Rust](https://rustup.rs) and:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-tools --version 1.264.0 --locked
```

Then, in your Flab repository, `sh connectors/tasks/build.sh`. Commit `main.wasm`, `built-from.sha256` and `Cargo.lock` with the rest.

## Ask a server and give tickets

This asks for page after page, encodes what goes into the address, and turns seconds since 1970 into a time.

TypeScript:

```ts
import { connector, count, Problem } from '@forkline/flab-connector'

interface Card { ref: string; name: string; url: string; done: boolean; owners?: string[]; column: string; touched: number }
interface Page { cards: Card[]; next: string | null; all: number }

export default connector<{ server: string; board: string }>(async function* ({ settings, fetch }) {
  const base = `${settings.server}/boards/${encodeURIComponent(settings.board)}/cards`
  let next: string | null = ''
  while (next !== null) {
    const answer = await fetch(next === '' ? base : `${base}?cursor=${encodeURIComponent(next)}`)
    if (!answer.ok) {
      throw new Problem(`The server answered ${answer.status}.`, 'Look at the connection.')
    }
    const page: Page = await answer.json()
    for (const card of page.cards) {
      yield {
        ticket: {
          id: card.ref,
          title: card.name,
          url: card.url,
          state: card.done ? 'closed' : 'open',
          people: card.owners ?? [],
          labels: [`column:${card.column}`],
          changed: new Date(card.touched * 1000).toISOString(),
        },
      }
    }
    if (next === '') yield count(page.all)
    next = page.next
  }
})
```

Rust. For the time, add `chrono = { version = "0.4", default-features = false, features = ["alloc"] }` to `Cargo.toml` (without its clock, which a connector doesn't have):

```rust
use chrono::{DateTime, SecondsFormat};
use flab_connector::{Flab, Problem, State, Ticket, connector, encode};
use serde::Deserialize;

#[derive(Deserialize)]
struct Card {
    #[serde(rename = "ref")] // `ref` is a word of Rust
    reference: String,
    name: String,
    url: String,
    done: bool,
    owners: Option<Vec<String>>,
    column: String,
    touched: i64,
}

#[derive(Deserialize)]
struct Page {
    cards: Vec<Card>,
    next: Option<String>,
    all: u64,
}

connector!(tickets);

fn tickets(flab: &Flab) -> Result<(), Problem> {
    let (server, board) = (flab.setting("server"), flab.setting("board"));
    let base = format!("{server}/boards/{}/cards", encode(board));
    let mut address = base.clone();
    let mut first = true;
    loop {
        let answer = flab.fetch(&address)?;
        if !answer.ok() {
            return Err(Problem::new(
                format!("The server answered {}.", answer.status),
                "Look at the connection.",
            ));
        }
        let page: Page = answer.json()?;
        for card in page.cards {
            let state = if card.done { State::Closed } else { State::Open };
            let changed = DateTime::from_timestamp(card.touched, 0)
                .map(|time| time.to_rfc3339_opts(SecondsFormat::Secs, true));
            flab.ticket(Ticket {
                people: Some(card.owners.unwrap_or_default()),
                labels: Some(vec![format!("column:{}", card.column)]),
                changed,
                ..Ticket::new(card.reference, card.name, card.url, state)
            });
        }
        if first {
            flab.count(page.all);
            first = false;
        }
        let Some(next) = page.next else {
            return Ok(());
        };
        address = format!("{base}?cursor={}", encode(&next));
    }
}
```

- **A `Problem` says why there is nothing, and what the person can do.** Flab shows both.
- **Any status is an answer,** also 404. Look at `ok` or `status`.
- **`fetch` only reaches the servers that `talks-to` names.**
- **A `POST` needs `changes: true` in `extension.yaml`, also if it only reads,** such as a search or GraphQL: Flab can't tell the two apart. The person is then asked before the connector runs.

```js
// TypeScript
await fetch(url, {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({ open: true, skip, take: 50 }),
})
```

```text
// Rust: `flab_connector::json!` comes with the library, so add nothing to Cargo.toml
use flab_connector::{Init, json};

let body = json!({ "open": true, "skip": skip, "take": 50 }).to_string();
let answer = flab.fetch_with(&url, Init {
    method: "POST",
    headers: &[("content-type", "application/json")],
    body: Some(body.as_str()),
})?;
```

- **Pages by `skip` and `take`:** add up what came, and stop at an empty page or when you have the total.
- **Give `count` once, with the total from the first page;** it is fine when it isn't more than you give.

What the code gets:

| TypeScript | Rust | What it is |
| --- | --- | --- |
| `settings.project` | `flab.setting("project")` | What the person wrote into the connection. One that they left out is empty, and a token's is never given. A name that `extension.yaml` doesn't declare is a mistake. |
| `signedIn` | `flab.signed_in()` | Whether Flab adds a token to the requests |
| `encodeURIComponent(part)` | `encode(part)` | A part of an address, such as a value of the query |
| `await fetch(url)` | `flab.fetch(url)?` | An answer: `status`, `ok`, headers, the body as text or JSON |
| `await run('gh', ['api', 'user'])` | `flab.run("gh", &["api", "user"])?` | Starts a program that `runs` names, and gives `code`, `output` and `errors` |
| `yield { ticket }` | `flab.ticket(ticket)` | One ticket |
| `yield count(n)` | `flab.count(n)` | How many there are, if that is more than you give |
| `yield note(text)` | `flab.note(text)` | What isn't there, and why |
| `throw new Problem(problem, todo)` | `return Err(Problem::new(problem, todo))` | There is nothing |

`count` and `note` are imported from `@forkline/flab-connector`. All of it, with `each(items, one)` to ask several things at once, is in `connector.d.ts` next to your `main.ts`. `tsconfig.json` points an editor to it; `flab check` doesn't check types, but `npx -p typescript tsc -p connectors/tasks` does. In Rust the whole library is in your connector, `flab-connector/src/lib.rs`. It needs `serde`, `serde_json`, `base64` and `wit-bindgen`, and no async runtime. A newer Flab doesn't change your copy, and an old one keeps working: to get a newer one, copy `flab-connector/` from a new connector. Add crates that compile to WebAssembly in `Cargo.toml`. A connector has no files, clock or random numbers, so a crate that needs them doesn't work. npm packages: see [Packages from npm](extensions.md#packages-from-npm). [Extending Flab](extensions.md) also has [programs that print](extensions.md#a-program-that-prints), in any language, and [WebAssembly](extensions.md#in-webassembly).

## What a ticket has

| Field | Value |
| --- | --- |
| `id`, `title`, `url` | A text each. They have to be there. |
| `state` | `open` or `closed`. It has to be there. |
| `reason` | Why it is closed: `done` or `not_planned` |
| `container` | Where it is, such as a repository |
| `people`, `labels` | A list of texts |
| `milestone` | A text, or none |
| `changed` | A time with its zone, such as `2026-12-24T09:30:00Z` |
| `text` | Markdown |
| `changes` | What would solve it, such as pull requests: `id`, `url`, `state` (`open`, `merged`, `closed`) |
| `more` | What only your tracker has, under the name of the connector |

**Facts**, which all can be left out. A person's panels can filter and sort by them, so say only what you saw.

| Field | Value |
| --- | --- |
| `type` | `issue`, or `change` such as a pull request |
| `author`, `opened` | Who opened it, and when |
| `from` | Who that is: `you`, `team`, `outside` or `bot` |
| `last_from`, `last_by`, `last_at` | Who wrote the last comment or review that wasn't a bot's: `you`, `team` or `outside`, the name, and when |
| `answered` | Has a person of the team, you included, ever written a comment or review: `yes` or `no` |
| `unanswered_since` | The first word, the opening included, after the last one of you or the team |
| `closes` | Of a pull request: the ids of the tickets that it closes. `[]` is none. |
| `branch`, `branch_repository` | Of a pull request: the branch with its changes, and the repository of that branch |
| `commit`, `fork` | Of a pull request: its newest commit, and whether the branch is in another repository |
| `session` | The address of a session of Claude that it names. In TypeScript, `sessionIn(text, message)` finds one where the text says it itself, not in a quote or in code. Flab takes no other kind of address. |

- **A pull request can be a ticket of its own:** `type: change`, with itself as the only one of `changes`. Flab then says its `draft`, `checks`, `review` and `asks_me`.
- **A bot is what your tracker calls one,** not what a name looks like.
- **Say `no` only if you saw everything that was written.** If you looked at the last comments only, leave `answered` out unless one of the team is among them, and `unanswered_since` can be later than the truth.
- **What you can't tell, leave out,** such as who an account was that has been deleted.
- **Who belongs to the team** is often a setting of the connection, when the tracker doesn't say it.
- A time that is more than a day ahead isn't believed, and counts as not known.

**"None" and "not known" are different.** `[]`, or `null` as the milestone, says that there is none. What you couldn't find out you leave out (in TypeScript `undefined` does the same; in Rust `None`), and Flab shows it as not known. So if a server leaves out `owners` for a card that nobody has, give `[]`. If it leaves it out because it doesn't say, leave `people` out.

**A time needs its zone.** If the server writes one without, find out which it means, and leave `changed` out if you can't. TypeScript: put it on the text (`` `${card.touched}Z` `` for UTC, or `+01:00`), and don't give a text without one to `new Date`. Rust: `format!("{}Z", card.touched)`, or with its offset.

**A column or a status** goes best into `labels`, such as `column:doing`: the board can make its columns from labels with a prefix. `more` is for the rest, under your connector's folder name: `more: { tasks: { column: 'doing' } }`, in Rust `more: Some(json!({ "tasks": { "column": "doing" } }))`. No tool that comes with Flab shows it, except for GitHub's; a tool of yours can.

### A change of a ticket

| Field | Meaning | If it's missing |
| --- | --- | --- |
| `id`, `url` | Such as `acme/shop#319`, and its address | The ticket is left out |
| `state` | `open`, `merged` or `closed` | The ticket is left out |
| `draft` | `true` or `false` | "Not known if it's a draft", and it isn't called approved or ready |
| `review` | `waiting`, `approved` or `changes_wanted` | "Review not known" |
| `checks` | `none`, `running`, `passed` or `failed` | "Checks not known" |
| `mine` | `true` if the one who is signed in made it | It doesn't say that you should repair it |
| `asks_me` | `true` if the one who is signed in is asked for a review | It doesn't say that you are asked |

### What Flab takes

- **No two tickets of a connection have the same `id`.** It is what people call the ticket, such as `acme/shop#318`. One that comes twice counts once, as it was last.
- **`url` is where a person can look at it,** with `http` or `https`.
- **Flab adds the `connection`,** so a reference is `{connection: work, kind: flab/ticket, id: "acme/shop#318"}`.
- A closed ticket without a `reason` is just "Closed". A work item from a ticket without a `text` has only the title and the address.
- **A field that Flab doesn't know is ignored,** and `flab check` says it.

### Limits of tickets

| What | Limit | At the limit |
| --- | --- | --- |
| Time to answer | 30 seconds, or what the provider says, up to 600 | Flab ends it through the handle that started it. The connection says so. |
| What it writes | 5 MB for a command and 16 MB for a connector, or what it says, up to 16 | The same |
| Tickets of a connection | 500 | The rest is counted, and not kept |
| Connections | 20, the first by name | The others say that there are too many |
| Providers at once | 4, and one for each connection | The next waits |
| `id`, `container`, a person, a label, a milestone | 200 characters | The ticket is left out |
| `title` | 500 characters | The ticket is left out |
| An address | 2,000 characters | The ticket is left out |
| `branch` | 1,000 characters | The ticket is left out |
| `people`, `changes`, `closes` | 20 of each | The ticket is left out |
| `labels` | 100 | The ticket is left out |
| `text` | 10,000 characters | It is cut, and the work item says so |
| `more` | 2,000 characters | The ticket is left out |
| Notes | 5, of 300 characters | The rest is left out |
| A setting of a connection | 1,000 characters, on one line | It is a mistake in the file |

**Flab asks while a tool that shows tickets can be seen:** the page asks every 20 seconds whether there is something new, and only that lets a provider run. It runs every minute for each 100 tickets, or less often if the provider says so with `minutes`. After a failure it waits 5 minutes, or until "Look again". An answer is kept for 2 minutes after the last look, and then it is gone.

### What GitHub and Forgejo give

| | GitHub | Forgejo |
| --- | --- | --- |
| `reason` | Yes | No. An issue is only open or closed. |
| `changes` | Pull requests that close the issue | The same, from the history of each of the first 100 issues |
| `review` | If the repository demands one. Otherwise GitHub gives nothing. | One more request for each open pull request. "Approved" means that someone approved, and nobody objects or is still asked. How many the repository demands isn't looked up. |
| `checks` | Yes | One more request for each open pull request. Its state "warning" isn't known. |
| `mine`, `asks_me` | Yes | Only with a sign-in |
| Pull requests as tickets (`give`) | A second question, for those that the filter finds | The first 100 say their branch, reviews and checks |
| `closes` of one | The issues that GitHub links to it | Only with issues in the same connection, from their histories |
| `more` | The status in a GitHub Project, if the connection asks for it | Nothing. Its projects aren't in the API. |

## Agents instead of tickets

A connector can give the agents that work elsewhere: `provides: { flab/agent: main.ts }`, and `yield { agent }` for each one. A connector gives one kind, except that the code of its agents can also give [automations](#automations).

| Field | Value |
| --- | --- |
| `id`, `state` | They have to be there. `state` is `queued`, `starting`, `working`, `waiting`, `asking`, `done`, `failed`, `stopped` or `unknown`. |
| `parent` | The `id` of the agent that started it, of the same connection |
| `word` | The other side's own word for the state |
| `title`, `role`, `url`, `container` | What it is, and where the work is |
| `started`, `ended`, `since` | Times with their zone. `since` says since when it is in its state. |
| `doing`, `asks`, `why` | One line each |
| `waits_for`, `seconds` | A number of agents, and of seconds of a runner |
| `unread` | What is only read when a person selects the agent, in a few words |
| `session`, `task` | The session here that started it, and the id of its newest work, if the service says them |
| `reports` | Up to 5 of `{ what: 'pull_request' \| 'result' \| 'error', url, state, text }`. A report is what the service says, and never a passed check. |

Long texts are cut. A connection has at most 200 agents, and `count` says how many there are.

**Flab asks every 30 seconds, and every 5 while one is starting, working or asking,** and only while somebody looks. So there is no `minutes`. When a server answers `429`, Flab waits as long as it says. When a look fails, the agents stay as they were.

**A look should cost little,** because a server counts requests. Read what is finished once: `await keep(text)` asks Flab to hold a text of at most 512 kB, and the next look of the same connection has it as `kept`. It is only in memory, only after a look that went well, and gone 2 minutes after the last one. So the connector has to work without it too.

**Such a look only reads:** `GET` and `HEAD`, also with `changes: true`. A token that can do more can have a second one next to it, which is used instead for looking:

```yaml
  read_token:
    title: "File with a token that can only read"
    optional: true
    secret: { server: "{server}", for: looking }
```

`flab check` can't try such a connector with recorded answers yet.

### When a person answers, writes, wakes or cancels

**Your code never changes anything itself.** The file says which requests do, and Flab sends one of them when a person presses a button of Flab's own page:

```yaml
talks-to: ["https://api.example"]
writes:
  answer: { send: "POST /runs/{id}/answer", with: { question: "{question}", text: "{text}" } }
  reply: { send: "POST /runs/{id}/messages", with: { text: "{text}", idempotency_key: "{key}" } }
  wake: { send: "POST /runs/{id}/wake" }
  cancel: { send: "DELETE /runs/{id}", with: { open: "{open}" } }
```

These four are all there are, and you leave out what the service can't do. `send` is a method and a path on the only server of `talks-to`, with `{id}` as one part of it. `with` has the fields of the JSON that goes with it: a plain text, or one of these values.

| Value | | Has to be in |
| --- | --- | --- |
| `{text}` | What the person wrote | `answer`, `reply` |
| `{question}` | The id of the question that they saw | `answer` |
| `{open}` | The ids of the agents that they saw as open | `cancel` |
| `{key}` | Stands for the press. The same if they send it again, because nobody knows whether it arrived. | `reply`, and allowed everywhere |

**They have to be there because the service must be able to say no:** that this question isn't open any more, that other agents are open now, or that it has this message already. If a service can't, leave the change out.

For a press, the function gets `change` and gives one `changed`:

```ts
export default connector(async function* ({ change, send }) {
  if (change) {
    const answer = await send()
    if (answer.ok) yield { changed: { result: 'done' } }
    else yield { changed: { result: 'refused', reason: (await answer.json()).message } }
    return
  }
  // …and here the agents
})
```

- **`send()` works once,** takes nothing, and gives an answer like `fetch`. What you `fetch` besides can only read, and no redirect is followed.
- **Say `done` only if the service took these words.** Some say yes to a second answer and use the first.
- **`refused` can have `now`,** with what is true instead: `state`, `word`, `question` (`id`, `text`, `options`, or `null` if none is open), and `open` with the agents that a cancel would end (`id`, `title`, `role`, `state`, `word`). The page shows it, and the person decides again. A list that has more than 500, or one without an `id`, isn't shown at all, and the same `id` twice is shown once.
- **Flab decides how it ended** from the request itself: after an answer of 400 to 499 it is refused, and without a whole answer nobody knows, whatever the code says.

The library for Rust doesn't have this yet, so for now it needs TypeScript.

### What Flab looks for

A look can get `find`, a list of ids that were started with your service and that weren't among what you gave. Read each and give what you find as an agent with `asked: true`. Flab keeps that apart, and doesn't name the id again while it runs, also if you give nothing for it.

The ids come from the person's conversations. If your connector gets no token, Flab first asks the person, below the map, and until then `find` stays empty ([0084](decisions/0084-forkline-on-the-map.md#before-an-id-goes-out)). So work without it.

### When a person reads one

While somebody looks at one agent's conversation, the function gets `about`, its `id`. Then it gives one `talk` and then `entry` lines, and no agents. It can use `keep` as above, one text for each conversation.

`talk` is what a person has to see before they press anything: `what` (`foreman`, `worker` or `task`, and only a foreman can be written to), `state` and `word`, `title` and `container`, `why` it stopped and why it waits (`hold`), the open `question` with its suggested answers, the agents that a cancel would end (`open`, and `also` what ends with it), what `can` be done now, why the rest `cannot`, and why the `token` can't change anything.

Flab shows up to 10 `options` of a question, each of up to 500 characters, and says how many it left out. A question text of more than 8,000 characters is cut, and Flab then offers no answer to it. After a `429`, Flab asks the connection nothing until the time is over that the service named.

An `entry` has a `key` that stays the same from one look to the next, a time `at` with its zone, and a `type`: `message` (what a person wrote, with `task`, the service's id of the work it started), `answer`, `question`, `worker`, `report` (what the service says, never a passed check) or `note`. `connector.d.ts` lists the fields of each. Flab keeps the newest 500 and cuts long texts.

The messages that were sent from Flab and that the service doesn't list yet are added by Flab from its journal, so your code leaves them out.

## Automations

A connector that gives agents can also say what starts by itself on the other side, such as routines, with the same code:

```yaml
provides: { flab/agent: main.ts, flab/automation: main.ts }
```

The function is then called with `give: 'flab/automation'` when somebody looks at that list, and gives one `automation` for each thing instead of agents. It only reads: `GET` and `HEAD`. Flab starts, pauses and changes none of them.

```ts
export default connector(async function* ({ give, fetch }) {
  if (give === 'flab/automation') {
    yield { automation: { id: 'r1', title: 'Fix failing checks', days: 7, starts: [] } }
    return
  }
  // …and here the agents
})
```

| Field | Value |
| --- | --- |
| `id`, `title` | They have to be there |
| `url` | Where a person can change it |
| `word`, `when`, `covers`, `note` | The other side's own word, what starts it, what it covers if that isn't addresses, and one line about it |
| `on`, `next` | Whether it is on, and when it starts next, if the service says |
| `repositories` | Their addresses with the host, or not at all |
| `days`, `more` | For how many days back the starts are, and how many more there are |
| `starts` | Up to 10, the newest first |

A start has `at`, and can have `outcome` (`left`, `nothing`, `failed` or `skipped`), `word`, `why`, `repository`, `url` and `left`, up to 5 of `{ url, what }` where `what` is `pull_request`, `comment`, `review` or `commit`. **Give an outcome only if the service says one.** A task that ended isn't a success. What became of a pull request is for the Git host to say, so Flab takes no such word from you.

A connection has at most 100 automations. Flab asks it at most every 5 minutes while somebody looks, unless the person presses to look again. Use `note(...)` for what is missing, such as a right that the token lacks, and `keep` so that you don't try a refused address at every look.

## Settings

A setting is something that each connection says, such as the server:

```yaml
settings:
  server: { title: Server, hint: "https://tracker.example" }
  state: { title: Which ones, choices: [open, closed, all] }
  person: { title: Who has it, optional: true }
```

A setting that is about the person, such as their account, gets `yours: true`. Flab's page writes it only to the person's own file, never to the one in the Flab repository ([0101](decisions/0101-shared-and-yours.md)). A token's file is always like that.

A setting has a `title` for the form, an example as `hint`, `advice` on what to choose and why, `optional: true` if it can be empty, and `choices` if there are only some values (the first one is the usual one). `advice` is one line of at most 300 characters. Leave it out if the title says it all. Without `optional` a connection has to fill it in. With `more: true` the form has it behind "More options", for what few people need; a setting that has to be filled in can't be there. A value that goes into an address has to be checked or encoded (`encodeURIComponent`).

### What most people want

`offers` are choices that the form begins with. Each has a title in the words of the person, and the settings that go with it:

```yaml
offers:
  - title: Issues assigned to me
    settings: { give: issues, filter: "is:open assignee:@me" }
  - title: Pull requests that wait for my review
    settings: { give: pull requests, filter: "is:open review-requested:@me" }
```

The first one is chosen already, and gives the connection its name. "Something else…" shows the settings themselves. A connector has at most 6 offers. An offer can't fill in what is about the person, nor a server in `talks-to`. Without `offers`, the form begins with the settings.

## A token

```yaml
talks-to: ["{server}"]
settings:
  server: { title: Server }
  token:
    title: File with a read-only token, outside of this repository
    optional: true
    secret: { server: "{server}", header: authorization, form: "Bearer {}" }
```

`header` can be any header, such as `X-Api-Key`, and `form: "{}"` sends the bare key.

The connection names a **file** with the token. Make a token that can only read, put it into a file outside of your Flab repository, and run `chmod 600` on it. **Flab reads it and adds it to the requests to that one server. Your code never sees it,** so don't build an `authorization` header. `form` has `{}` where the token goes. A token is only sent over `https`, or to this computer.

`talks-to` lists the servers: `https://api.example`, `https://{team}.example.com`, or `{server}`, which the person fills in. A server is written without a path, in small plain letters and as Flab [reads it](decisions/0075-where-typescript-runs.md#which-servers).

`runs: { gh: "Install it from https://cli.github.com." }` names programs that the code may start. A program is not locked in, so such a connector can do whatever you can. While one is missing, the page shows this text before the form. What stands between backticks in it is a command, which gets a button to copy it, as in "Then sign in with `gh auth login`". The same goes for the `todo` of a `Problem`.

## Record what the server answers

`recorded.json` is a list of cases. `flab check` runs your code against each one, without a network, a program or a token:

```json
[
  {
    "name": "one open issue",
    "settings": { "server": "https://tracker.example", "project": "shop" },
    "answers": [
      {
        "fetch": "https://tracker.example/api/issues?project=shop",
        "json": [{ "number": 7, "title": "Receipts are off", "link": "https://tracker.example/7", "done": false }]
      }
    ],
    "tickets": [{ "id": "shop#7", "title": "Receipts are off", "state": "open" }]
  },
  {
    "name": "no sign-in",
    "settings": { "server": "https://tracker.example", "project": "shop" },
    "answers": [{ "fetch": "https://tracker.example/api/issues?project=shop", "status": 401 }],
    "problem": "wants a sign-in"
  }
]
```

| In an answer | Says |
| --- | --- |
| `fetch` | The address, exactly as the code asks it, also the query. If needed `method` and `body`. |
| `body` | What the code has to send. JSON is compared by what it says, in any order, written here as JSON or as a text; anything else has to be the same text. |
| `status` | 200 if it isn't there |
| `headers` | Headers of the answer |
| `json` or `text` | The body |
| `run` | Instead of `fetch`: `["gh", "api", "user"]`, and `code`, `errors`, `json` or `text` |

A case has a `name`, the `settings` of a connection, the `answers`, and what should come of it. **Each case needs every setting that isn't optional, also the token's,** with any path: the file isn't read.

- **`tickets`:** those that should come out, in this order, each with the fields that you want compared. `flab check` says what differs: `Ticket shop#7: `state` is `open`, expected `closed``. Without it, nobody looks at what came out, and the check says so.
- **`count`:** the number that the code should give with `count`.
- **`problem`:** words of the problem that it should end with.

Record only what a case asks: an answer that is never asked for fails, so a second page that the code forgets shows. Ask your server once (with `curl`, for example) and paste what it says, without anything private.

## Check

```sh
flab check connectors/tasks
```

**It shows** that the code builds and runs, that it asks what you recorded, that its tickets are ones that Flab reads, and, with `tickets`, that they are the right ones.

**It doesn't show** that your server answers like your recording, that the key is sent or accepted (no file is read, and no header is looked at), that redirects or the address of the server work, or that your TypeScript types are right. Connect it, and look at what Flab says there.

In TypeScript, `console.log` writes to what `flab check` shows when a case fails. A Rust connector has no log: put what you want to see into a `Problem` or a note.

## Connect it

1. Commit the folder. "Share with your team" makes a commit, so your Flab repository has to be a Git repository.
2. Run `flab`, which starts Flab if it isn't running and opens it.
3. In **Settings**, choose **Connections**, then your connector's title, fill in the fields and press **Add**. This is only yours, in `connections/` of Flab's data folder. **Share with your team**, under **More** in its line, puts what you tick into `connections/` of your Flab repository.

Or write `connections/work.yaml` in your Flab repository yourself:

```yaml
uses: tasks
title: Work
settings: { server: "https://tracker.example", project: shop }
```

Each person can lay a file with the same name over it, value by value, and a needed setting that it leaves out is asked of each person ([0101](decisions/0101-shared-and-yours.md)).

Tools that read tickets show them. [`examples/tools/tickets`](../examples/tools/tickets) is a board: copy it into `tools/` of your Flab repository. Below it, Flab says how many tickets each connection gave, or what is wrong. A folder with the same name as a connector that comes with Flab goes before it.

## What a person is asked to allow

A connector that only reads the servers it names needs nothing. A person who sets a connection up on Flab's page allows it by saving, and the form says what it will do. Flab asks before the first run of one that came another way, such as with a `git pull`, when a connector:

- gets a token, from a file that the person names,
- has `changes: true`,
- has `writes`,
- starts programs with `runs`, or
- has several servers, of which one is a whole setting such as `{server}`, so it could pass on what it reads.

A connector with `flab/automation` says in this question that Flab also reads what starts by itself there. Adding it to a connector that people have asks nobody again.

A connector with `flab/agent` that gets a token says in this question that it gets the ids of tasks that your conversations started there. One without a token is instead asked about, next to the map, before it gets the ids of tasks that a conversation started ([What Flab looks for](#what-flab-looks-for)). That yes is for one conversation or for all, and holds until its servers or programs change.

It asks again only if the connector gets at more: another server, token, program or request. Another version of the code or another filter asks nobody.

The question says which of these it is, which file the token is in and where it goes. For a `.wasm` it also says that this is compiled code, with its size and a hash, because nobody can read it there. [0075](decisions/0075-where-typescript-runs.md#what-needs-a-yes) says why.

## Common mistakes

| `flab check` says | Why, and what to do |
| --- | --- |
| `…which isn’t one of its servers` | The address isn't in `talks-to`. Add its server there, or build the address from a setting. |
| `It asked for GET …, and there is no recorded answer` | The address in `recorded.json` differs, maybe only in the query. Copy it from the message. |
| `The answer for GET … is recorded, and was never asked for` | The code stops early, such as after the first page, or the case records too much. |
| `There is no setting url that the code can read` | The name differs from `settings` in `extension.yaml`. |
| `Ticket shop#7: title is missing` | The code gave nothing for it: compare the names with the recorded answer. A number has to become a text: `` `shop#${issue.number}` ``. |
| `A ticket has containr, which Flab doesn’t read` | A field is misspelled. |
| `An extension can only read, and POST could change something` | Use `GET`, or, if the server only takes `POST`, write `changes: true` in `extension.yaml`. |
| `The server answered undefined`, `value is not iterable` | In TypeScript: an `await` is missing before `fetch` or `answer.json()`, or the answer has another shape than the code expects. |
| `…isn’t what the connector expects: missing field …` | In Rust: a struct doesn't fit what the server sends. Name a field as the server does with `#[serde(rename = "…")]`. |
| `main.ts needs an export default connector(async function* …)` | The function has to be exported like that, and `yield` what it finds. |
| `The setting project is missing` | A case needs all settings that aren't optional. |
| `recorded.json has no cases`, `nobody compared the tickets` | Notes: record answers, and what should come out. |
| `There is no file main.wasm` or `main.wasm wasn’t built from the code as it is now` | `sh connectors/tasks/build.sh` |
| `The connector has a mistake: … (src/lib.rs:43)` | A Rust panic, such as an index that isn't there. Return a `Problem` instead. |

`println!` does nothing in a Rust connector, and `console.log` only shows when a case fails.
