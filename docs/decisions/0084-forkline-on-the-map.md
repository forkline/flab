# 0084. Forkline is a connection that shows its agents, and writes only when you press a button of Flab's

**Accepted** on 24 December 2026. Changed before anything was built on it: it asked for a second token to write with, and it put everything of a connection at the end of every map.

## Context

A foreman on your computer hands work to Forkline with its harness's own tools ([0081](0081-every-way-of-working.md)). Some of that work is a foreman again, which asks you things. [0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is) planned to only look first and to talk later. **Both now come together,** because a foreman that you can see asking and can't answer is half a tool. Running Flab's own stages there stays later. Flab starts no tasks and manages no routines, settings or billing. Routines are shown and only read ([0021](0021-triggers-in-products.md#one-that-lives-elsewhere), [what is read](../plans/wave-4-work-everywhere.md#3-automations-and-what-they-left)).

What Flab can rely on is Forkline's public API: its [OpenAPI file](https://api.forkline.dev/v1/docs/openapi.json) and [documentation](https://forkline.dev/docs/reference/endpoints). Nothing here was tried against a server when it was decided. [Experiment 63](../experiments/0063-the-first-look-at-a-real-forkline.md) looked at a real one, reading only, in an account without a foreman run.

## Decision

### The connection

**One connector, `forkline`, inside Flab, for one server that it names,** `https://api.forkline.dev`. So no connection file can send a token anywhere else.

**One token is enough,** kept like Forgejo's ([0070](0070-providers-and-connections.md)). It can be one that may write:

| Setting | Scopes | Used for |
| --- | --- | --- |
| `token` | `runners:read`, and `runners:write` to send | Everything |
| `read_token`, optional | `runners:read` | If there is one, everything but a press |

Forkline has no right for talking alone: `runners:write` also starts and stops runners. So **Flab's core holds the line, and not the connector:** outside of a press it lets through only `GET` and `HEAD`, whatever the token could do and whatever the connector asks, and in a press only the addresses under `writes`. With a token that can only read, everything can be seen, and the strip says why nothing can be sent.

**You allow the connection once,** by setting it up on Flab's page ([0075](0075-where-typescript-runs.md#what-needs-a-yes)). The form says before you save what you allow with it: it names the file of each token, the server, that the ids of tasks that your conversations started there go to it ([Before an id goes out](#before-an-id-goes-out)), and the only four things that Flab will ask to change: answer, reply, wake and cancel, each with its address and what goes with it. It asks again if a server, a token or one of these four changes, and not for another version of the code.

### A press is the yes, and only a press

- **Send, Send answer, Wake again and Cancel are Flab's own buttons,** in the strip under the tool ([0057](0057-the-field-is-flabs.md)), with its protections against stray clicks and keys. A press approves that one request. No second dialog, except for Cancel, which shows what it takes with it.
- **Only Flab's page can ask for it.** No tool, no agent and no program with Flab's token, as for allowing a command. A tool can still suggest a text, and you send it.
- **Only in such a run does Flab let through more than reading:** the one request of this press, and nothing else. **Flab makes it, and not the connector:** the method, the address and each field are in the connector's file under `writes`, and Flab puts in what you saw and wrote. The code only says when, once, and what the answer means. No redirect is followed. With a `read_token`, the other token is only added in such a run.
- **Each is written to the journal before it's sent** ([0003](0003-definitions-and-records.md#a-journal-before-anything-happens)): who, where, the exact words, and then how it ended.
- **Flab says how it ended, from what it saw of the request,** and the connector can only fill that in:

| | When | "Send again" |
| --- | --- | --- |
| `done` | The server said yes, and the connector understood the answer | No |
| `refused` | The server said no (400 to 499), or took other words | No. The next press is a new one. |
| `failed` | Nothing left this computer | Yes |
| `unknown` | It was sent, and there is no whole answer, one that nobody understands, a redirect or a mistake of the server. Or Flab was stopped in between. | Yes, with the same key |

- **Nothing is sent a second time by itself,** not after a new start either. The same press again gets how it ended. Once a try was unclear, only a `done` makes it clear: a refusal the second time says nothing about the first.
- **One at a time for each foreman.** A second press, also from another tab, is told to wait. Closing the page stops nothing. After a press, the next look is due at once.

### Which agents

Agents without a run or conversation of Flab come in a list of their own ([0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)).

| Shown | From |
| --- | --- |
| Foreman runs that are working, waiting, ask or stopped, and those that ended in the last 2 days | `GET /foreman-runs` |
| The workers of those that are working, waiting or ask | `GET /foreman-runs/{id}`, `GET /foreman-runs/{id}/workers` |
| Tasks that an agent or a program started (`origin` `mcp` or `api`): queued | `GET /runners/list`, `GET /tasks/{id}` |
| The same, ended in the last 2 days | `GET /events`, `GET /tasks/{id}` |
| Runners that work on a prompt, outside of any run or routine | `GET /runners/list` |

**Of a run that ended or stopped, a look says only what the list says.** Its workers, its final report, why it stopped and its runner time are read when you select it, and until then it says "Select it to see its workers". A worker's whole answer is read then too, from `GET /tasks/{id}`.

**Two limits of the public API.** It doesn't say which task a running runner works on. So such work is shown as its runner, with the runner's name, until an event names the task. That can include work that nobody here started. And runs are listed by when they began, so an old run that ended lately can be missing.

At most 20 runs and 200 agents, and Flab says how many more there are.

**Nobody looks, nothing runs** ([0070](0070-providers-and-connections.md)). While a tool shows the agents, Flab asks every 5 seconds if one works or asks, and every 30 seconds otherwise, as Forkline advises for its events. The next look begins that long after the end of the last one, and a connection is never asked twice at once. `429` is obeyed by all that asks the connection: the map, the conversations and your presses. A press that comes before the time is over isn't sent, and says when it can be. Meanwhile the conversation says until when Flab waits and as of when it shows things, and the list of connections has both times. The wait is for the server and the token as they were: another one, or a token's file written again, begins anew. So news is 5 to 30 seconds old, and a question is only noticed while somebody looks.

**A look with nothing new costs little**, because the limits are the person's:

| | Requests |
| --- | --- |
| Two lists of runs, two of runners and the new events | 5 |
| For each run that is working, waiting or asks | 2 |
| For each task that is new or can have changed | 1, at most 50 in a look |
| For each task that a direct start call in a conversation names and no list has, when that conversation's map is looked at | 1, once, at most 3 in a look. The answer is remembered while Flab runs, "not found" too. One that hasn't ended is read again after nobody looked for 2 minutes. |
| An open conversation, besides: the run, its turns, its workers and what the token may do | 4, and 1 for each worker whose answer is new |

With 3 open runs that is 11 every 5 seconds, and with none 5 every 30. A conversation is asked every 5 seconds while its run works or asks, every 15 once it has said the same 6 times, and every 30 otherwise. The list of runs has no time of the last change, so open runs are asked each time. **Today asks less often:** when it opens and then every five minutes, and only while it is on the screen. It says how old an answer may be (`within`), so that it uses what the map or a conversation just got. What a connection said is then kept for six minutes rather than two, so that the next look reads no more than the one before.

**A task that ended isn't read again.** For that Flab holds one text for the connector, at most 512 kB, and hands it back at the next look: what it read of tasks, and how far it read the events. It is only in memory, and gone 2 minutes after the last look, when the connection changes and when Flab ends. Then the next look reads the tasks again.

### On the map

A run is its foreman, and its workers hang below it. A worker is its line of work, also after follow-ups.

| Forkline | Flab |
| --- | --- |
| Run `working`, `waiting`, `needs_you`, `finished`, `cancelled` | `working`, `waiting`, `asking`, `done`, `stopped` |
| Run `stopped`, because a turn failed; for another reason | `failed`; `stopped` |
| Task `pending`, `claimed`, `running`, `suspended`, `completed`, `failed`, `cancelled` | `queued`, `starting`, `working`, `waiting`, `done`, `failed`, `stopped` |
| Runner with no known task: starting, or no turn said yet; running and busy; running and idle | `starting`; `working`; `waiting`. One that is gone isn’t shown, though Forkline still lists it. |

- **Forkline's own word is shown next to the state,** also "on hold" for a run without runner time.
- **Times are only what Forkline tells:** when a run began and ended, since when it is in its state, when its question was asked, when a worker or task started and ended. There is no history, so the lanes over time have the present state and nothing earlier.
- **No cost in money.** Runner time is shown with the run, not as a cost on the map.
- **A pull request, a result or an error is a report** ([0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)): "Forkline says". Never a passed check. The state of a pull request is the last one that Forkline heard of.
- **A lost connection changes no state.** The agents stay as they were, with "Last seen 3 minutes ago", while somebody looks.
- **All texts come from strangers** and are cleaned as tickets are.

**What hangs below an agent here.** Only an origin that no model wrote ([experiment 59](../experiments/0059-can-lab-find-the-id-of-work-started-elsewhere.md)):

1. a task or run that names the session of an agent that Flab knows. Forkline has no such field today.
2. a direct, completed call of the start tool of this connection's MCP server in Flab's record, whose result has `task_id`. With OpenCode this needs `codemode: false` for that server. OpenCode names the tool `forkline_start_task` and Claude Code `mcp__forkline__start_task`; Flab reads both, for every engine. The connection says which server it is, with the setting `mcp_server`, and without it the name is `forkline`. Flab goes by the name as it stands in the tool's name: both harnesses write `_` for a character that isn't a letter, a digit, `_` or `-`, so the setting has to be written that way. A run is found by the task of its foreman, and its workers come with it. Forkline names that task only when the run itself is read, which Flab does while it is open. So of a run that ended before Flab ever saw it open, Flab reads the one task that the call names, and the map shows that task and not the run with its workers.

A call that the harness records as failed opens no group. That is a limit: after a timeout or a lost answer it can have started something all the same, and such a run is found with "Agents on Forkline". A call that a script makes (`codemode` on) is seen in the record by its name only. No id is taken from what the script returned, from the arguments of a call or from a shell.

#### Before an id goes out

The ids of those calls are what Flab hands a connector as `find`, so that it reads the tasks that no list has. They are the only thing that goes from a conversation to a connection without a press. A connector without a token was never asked about, so **Flab asks before it gets the first one.**

- **The question is Flab's own, below the tool that would show the answer,** and never a dialog that comes up by itself. It names the connection, the servers of its connector, that the ids of tasks go and nothing else, and that they are from this conversation. Of a program it says that it can pass them on elsewhere too.
- **Two buttons, "Allow in this conversation" and "Always allow".** Not pressing is a no. The map works without it, and the question says what it leaves out. It comes only if something would go: not for a task that a list of the connection names already.
- **A yes holds as long as the ids go to the same place:** the same connector, servers and programs. If one of them changes, Flab asks again. It is kept with the other things that you allowed, only on your computer ([0101](0101-shared-and-yours.md)), and "Connections" takes it back. A yes for one conversation goes when the conversation is deleted, and none is taken from then on.
- **Only a person on Flab's page can give it.** No tool, agent, command or program with Flab's token.
- **A connection with a token has no question of its own here,** because the one that allows it says it: "It gets the ids of tasks that your conversations started there." That is so for every connector that gives agents. A yes from before these words said less, so Flab asks once more, and nothing goes until then. Neither has a command that only prints, which never gets an id.
- **One question** for all tools and tabs that show the conversation, and one answer for all of them.

**A conversation shows only what surely belongs to it.** One that has nothing on Forkline shows nothing of it: the simple case stays simple ([0081](0081-every-way-of-working.md)). So its map has, below the agent, what an origin above places there. It has the connection's group, folded, only if its record has a call of a start tool of that service whose task can't be placed.

- A call without an id is placed if Forkline names the session of that agent for work that no call with an id accounts for.
- The group says "Flab can't tell which of this was started here". It counts for nothing but what asks you: the line says "1 asks you on Forkline", and "Work on Forkline" if nothing else is there.
- A conversation without a start call asks Forkline nothing, and its page asks Flab nothing more than which connections give agents.
- A press on a row opens its conversation on the connection. The map stays, and "This conversation" leads back to it.

**All that a connection knows is the Agents tool's own choice.** Next to "This conversation" and "This run" it can follow a connection, such as "Forkline". The line gives no right over what is below. There is also a command, "Agents on Forkline". Those that ask you are first, and above the map is "As of" a time, or that there is no connection since then.

**Nothing looks current that isn't.** While Forkline wants to be left alone or can't be reached, the Agents tool says until when or since when, also above the map of a conversation, and the folded line says as of when. The times that Forkline gives are put onto the clock of this computer by the `Date` of its answers, if they differ by 3 seconds or more.

**A tool can read this too** (`reads: [flab/connection]`), as it can other kinds, and a tool needs it also for a conversation of a connection, next to `flab/conversation`. So do Flab's own. For one that isn't Flab's own, the person sees what that means in the Tools workspace, and before it runs if an agent made it: it sees the titles and questions of their agents on Forkline and other connections. It gets no token, no address of the connection and no words of an error. No tool gets more of a conversation there than what stands above its messages.

**A tool can't have Flab ask for what it made up.** It reads, chooses, shows and asks for something about only what a look has listed or what somebody has opened. To choose, show or ask for something about it, it needs `flab/connection` too, or shows it as one of its inputs. The answer is the same whether it isn't listed or the right is missing, and comes after the press. And each connection has one budget of 60 looks a minute, for its lists and its conversations together, whoever asks.

### Talking

**A foreman there is read and written to in Flab's own conversation tool,** opened from the map. It is a `flab/conversation` of the connection, with no engine and no copy here.

- **The strip says where it goes,** in one line: "☁ To Forkline · acme/shop", with the connection's title, the repository, and the connection's name if another is like it. The server's address is behind "…". It is there whenever something can be sent, and only then. The conversation above says "Runs on Forkline". The button says "Send to Forkline". Below it: "Starts a turn there and uses your runner time". Nothing goes along but your text.
- **`Enter` sends,** as in the strip of this computer, on a phone too, with the same rules against stray keys ([0057](0057-the-field-is-flabs.md)).
- **A lost connection is one line,** "No connection since 23:41. You see the last state.", with what went wrong behind "Details". One can still press. It then ends as refused, failed or unknown, as any press does, and the text stays.
- **Answers are whole,** with the time they are as of. There is no word by word, no tool calls and no agents' inner work.
- **A question** shows its suggested answers. Choosing one puts it into the field, and "Send answer" sends what is there, your own words too. Flab sends the id of the question that you saw, and the journal keeps what it said then. Other words under the same id make the button wait, as a new question does. More than 10 suggested answers, or one of more than 500 characters, are left out, and it says how many. A question of more than 8,000 characters is shown cut, says so, and can't be answered from here. If the question is gone, the strip shows the new one, keeps your text and waits again. What is open is what the run says, never what an older turn says, so the conversation and the box name the same question, and whom it is about. Forkline takes only the first answer to a question and says yes to a later one. So Flab reads the turn, and says if your words weren't the ones used.
- **A message is sent once.** Each gets a key when you press Send. "Send again" after an unclear end uses the same key. It is there only while the field has exactly those words, and for an answer while the question says the same: any other text is a new message, and what didn't arrive can still be read below. Flab never sends by itself. It shows your messages from its journal, marked "read with the next turn" while Forkline lists no turn of theirs, because a message can join another turn. After an unclear end, a message that Forkline then lists counts as this one only if it has the same words, is a person's, isn't older than the press by Forkline's clock, which Flab reads from the `Date` of its answers, wasn't there in a look that Flab made before the press, and no other press accounts for it. A press that arrived and whose turn isn't listed, because it joined another, takes such a message first. Two presses with the same words need two such messages, or neither counts. If Flab isn't certain, it stays unknown, for example after Flab has forgotten what it saw, 2 minutes after you last looked, before a message was listed. Once it is certain, the journal gets what confirmed it and when, and it stays so, and the words leave the field. One limit: a `Date` has whole seconds, so Flab takes a clock that is up to 2 seconds ahead for its own. Someone else's same words from that short before your press can count, also for a service that says no time and runs ahead.
- **Two tabs have one draft, but never under your fingers.** What is typed in another tab comes into a field only while that field doesn't have the keyboard, and the button then waits as after any change. Two that type at once each keep their own text, and sending clears only the same text. This holds below a conversation here too.
- **A stopped run** has "Wake again", and its field says "Send and wake". A finished one can be written to. A cancelled one has no field.
- **"Cancel run…"**, not "Stop", because it is final. It lists the open workers and routine runs that you are about to cancel, and sends the workers that you saw. If they changed (`409`), nothing happened: the new list is shown and you decide again. It says "Asked to cancel" until a later look says `cancelled`. Forkline compares only the workers: a routine run that started since you looked is cancelled too, without being shown.
- **The connector decides what you see:** the names, the questions and what is open. Flab decides what a press can send, and when. The question that allows the connection says both.
- **What can't be done says why,** in Forkline's words where it gives them: the message of a `409`, the sentence of a stop, an error. Where it gives only a code, such as `reach` or `inactive`, Flab has a sentence for it.

### What the contract lacks

[0072](0072-what-an-extension-is-made-of.md#the-contract) has room for all of it, without a new version:

| Lacks | Added |
| --- | --- |
| The only kind is `flab/ticket` | `flab/agent`, with a format and limits like a ticket's |
| No way to ask about one thing | `about` in the first line, to give one run's conversation as entries |
| No changing | `change` instead of `give`: what, on which, with your words and what you saw. And a question, `send`, that has Flab send it. |
| `changes: true` allows every `POST` in every run, and each token goes on every request | `writes` with the addresses that a `change` run can reach, `GET` and `HEAD` alone everywhere else, and a token that only looks, used instead of the other one there |
| Each run of a connector starts from nothing | `keep`, for one text that Flab holds in memory and hands back as `kept` in the first line |
| Freshness is counted in minutes | Seconds, and faster while something works or asks |

## What is left out

| | Why |
| --- | --- |
| Starting tasks, follow-ups to a task, starting or changing routines | The harness delegates ([0081](0081-every-way-of-working.md)) |
| Cancelling one worker, stopping a runner, deleting a run | Not asked for yet, and each is one more thing that can be destroyed |
| What goes along with a message, such as files or tickets | Then you would have to see what leaves your computer first. Later. |
| Webhooks | They need a public address |
| Notifications | They need looking while nobody looks. Today doesn't: it will ask [while it is open](../plans/wave-4-work-everywhere.md#3-since-you-looked). |
| Tool calls, live sessions, runner logs, usage in detail | Not part of the runs' API, or not needed to decide |
| Organizations | A token of one should work, with what Forkline hides from you. Not designed or tested. |

## Alternatives

| Option | Why not |
| --- | --- |
| Only look first | A question that you see and can't answer |
| Send ids to a connector without a token without asking | It would learn what a conversation started, and nobody was ever asked about it |
| Ask when the connection is set up | Most connections never get an id, and there is nothing to show yet that would say what for |
| Two tokens that have to be there, one to read and one to write | Then no look would carry the right to start and stop runners. But everybody would have to make and keep two tokens, to guard against what Flab's core already refuses: a look can't send anything but `GET` and `HEAD`, whatever the connector's code does. Who wants the second token anyway has `read_token`. |
| A group of the connection at the end of every map | A conversation that has nothing to do with Forkline would show work of others |
| Ask before each message | You pressed Send. People learn to say yes without reading. |
| Forkline's MCP server or command line | The API says more, with states and what you can do |
| Keep a process running that follows Forkline | It would work while nobody looks, which costs and needs a new kind of extension. Nothing shown needs it. |
| Only what Flab's own agents started | Work that a foreman there starts, or that you started elsewhere, is what you want to see too |
| Guess by title or time which agent started what | Never ([0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)) |
| A page of its own for Forkline | The same map and the same chat for all ([0081](0081-every-way-of-working.md)) |

## Consequences

- Flab changes something outside of your computer through a connector for the first time.
- Which task runs, and where it came from, would be clear with two small additions in Forkline. Without them Flab shows less, and nothing wrong.
- What you wrote to a foreman there stays in Flab's journal.
- Two `flab serve` on the same data folder don't know what the other one has on its way. Then only Forkline's own rules keep a message from arriving twice: the key, the question and the stop.
- **`container` has no host today,** only `acme/shop`. Forkline's API has the provider and the address, so the connector will say `github.com/acme/shop` ([0103](0103-a-repository-is-an-address.md)).
- What you see before you press comes from the connector's code. One that lies about which foreman this is can have you write to another one. So its code is a part of what you allow.

## Still open

- What reaches you while Flab isn't open. A question there shows on Today, which asks when it opens and then every 5 minutes.
- Whether runs of a connection also appear in the list of conversations.
- Whether 2 days is the right time for what ended.
- A tool that somebody puts into the folder runs without saying first what it reads, for every kind. One that an agent made is shown with that, and so is [one that you add](0072-what-an-extension-is-made-of.md#trust). One that comes into your own Flab repository with a `git pull` isn't.
- Which server a call was made to is known by the name that the harness has for it only. Another MCP server with the name `forkline` could hang any listed run below an agent. That is accepted: a press opens that run with its own question, so nobody answers one thing and means another.

## See also

[0057](0057-the-field-is-flabs.md) · [0070](0070-providers-and-connections.md) · [0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is) · [Step 23b](../plans/wave-4-the-working-day.md#step-23b-forkline-on-the-map)
