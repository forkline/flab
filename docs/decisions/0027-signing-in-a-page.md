# 0027. A page signs in with a link that works once, and Flab records who asked and calls a claim a claim

**Accepted** on 23 December 2026. One command for starting and opening came on 27 December 2026, and with it [Flab's own window](0108-the-desktop-app.md).

## Context

Flab's page needs access to the API, and programs already have a token in a file that only you can read. A web page can't read that file. Something has to hand over access, and a lot can go wrong on the way:

- Browsers send a cookie for `localhost` to every port, so any other local server would get it.
- What is in an address ends up in server logs, in the browser's history and in the referrer.
- **Every user of a computer can see the arguments of every program.** `xdg-open http://localhost:7373/#...` shows the link to all of them, before the browser has even started.
- Any program can listen on a free port, and browsers try two addresses for `localhost`: `127.0.0.1` and `::1`.
- `flab open` and `flab serve` are separate processes, and the core keeps no state in memory ([0012](0012-record-before-acting.md)).

A run can be started, answered, resumed and cancelled from the page, with a command, or by a program over HTTP. Tools, agents and automations ask too. If something surprising happened, you want to know where it came from.

Flab can't always know. Programs of yours can read Flab's token. A command looks the same whether you type it, a script runs it or an agent does. A record that says "a person" in those cases would be a guess, and Flab never guesses ([0012](0012-record-before-acting.md)).

## Decision

### Signing in

1. **`flab` and `flab open` make a link** such as `http://localhost:7373/#sign-in=<code>`. The code is random, works once and expires after two minutes. Browsers don't send what follows `#`. After the code there can be the address of a conversation, as in `#sign-in=<code>/work/conversation/<id>`, where the page goes then. [A notification](0108-the-desktop-app.md#a-notification-besides-the-window) uses that. It is [an address that only shows](0061-a-conversation.md#its-address) and that anybody can open without a code, so it lets nobody do more. Nothing else can follow the code: whatever does is dropped.
2. **The browser gets a file, not the link.** The file is in Flab's data folder, which only you can open, and it leads to the link. The link is also printed, for when the browser can't read the file.
3. **The page removes the code from the address,** keeps only that address if there is one, and exchanges the code for a key of its own with `POST /api/sign-in`. Only a page on `http://localhost:<port>` may do that. The page keeps the key in `localStorage`, which belongs to that address and port. A key works for 30 days. The page never sends it: [see below](#before-the-page-sends-anything).
4. **If a link is used twice, the key from the first time stops working.** One of the two may have stolen the link, and Flab can't tell which. The real user sees why, and opens Flab again.
5. **Codes and keys are in the database**, so any process of yours can make a link, and a restart signs nobody out.
6. **`flab serve` takes the port on both addresses**, or doesn't start. So no other program can answer for `localhost` while Flab runs.
7. **Only a port that Flab really is on is opened.** A running Flab holds a lock on a file with its port. The system releases it however Flab ends, so an old file isn't trusted.

The [recovery screen](0105-the-recovery-screen.md) has no script, so it can't read that key. It takes a link of `flab open` or a pass of the page once, and then has a key of its own.

The files of the page and the tools need no key. The page has to load before it can sign in, and a tool's frame has nowhere to keep a key.

### One command

**`flab` without a command is all that a person types.** It opens Flab in a [window of its own](0108-the-desktop-app.md) and ends. So the link, the code and the key are something that nobody has to meet.

**Where there is no window, or with `flab --browser`, it is the browser.** If no Flab of this data folder runs, `flab` serves in the terminal, and opens the browser once it listens. If one runs, it opens that one and ends.

- **The window signs in with a link as well.** The app gets it from `flab open` through a pipe, so it is in no argument and no file. If the page has to sign in again, the app gives it another code.

- **`flab serve` stays without a browser,** for a service and for SSH, and `flab open` makes another link for a running Flab.
- **Like `flab open`, it is refused in a tool's command and in a run,** because it signs a browser in.
- **A browser that can't be started doesn't stop Flab.** Flab prints the link instead.
- **Without a desktop no browser is tried:** on Linux, when there is neither `DISPLAY` nor `WAYLAND_DISPLAY`, it isn't WSL, and `FLAB_BROWSER` names nothing. Flab prints the link, and over SSH the command that forwards the port, with the same number on both sides ([why](#before-the-page-sends-anything)).
- **A taken port is an error,** with the command for a free one. Flab doesn't pick one by itself, because the key of a signed-in page belongs to the port. The window does, because it signs itself in, and it keeps the port that it got for the next time.

**The link stays, also on `localhost`.** Other users of the computer can connect there, and so can a program in a container that shares the network. And the key that the page gets is how Flab tells what was done on its page from what a program or an agent did with a command or the token, as far as it can tell ([who asked](#who-asked)).

### Before the page sends anything

While Flab isn't running, another user of the computer can take its port, or a program in a container that shares the network. A page that is still open would talk to it.

1. **The page asks whoever has the port to prove that it is Flab.** `POST /api/here` has a new random number and an HMAC-SHA256 of the number and the port, made with the page's key. Flab answers with another HMAC of the same, and of a random name that each start of `flab serve` has.
2. **The page then sends a pass in place of its key:** an HMAC of the port and that name, as `Authorization: Bearer <pass>`. It counts until this `flab serve` ends, and before that nobody else can have the port. After a new start, the page asks again and makes a new pass, so nobody is signed out.
3. **An answer is enough as long as the stream of events is open.** The stream breaks when Flab ends, and all tabs hear of it. Without a stream, each request waits for an answer of its own, and requests at the same time share one. If the shared question gets no answer, a request that joined it later asks once more: the time of that question can have been nearly over, for example after the computer slept, and somebody who presses then shouldn't read that Flab is gone. A wrong answer, or none within 10 seconds, looks like a Flab that is gone. The page tries again as seldom as before.
4. **The same goes for the way to the recovery screen and for the code of a link,** which proves itself in place of the key. A tool's frame loads only while the stream is open, and one that was still loading when Flab went away begins again.
5. **If the answer is "I don't know this key", the page asks you to sign in, and keeps the key.** A stranger can say that too. The page goes on by itself once Flab proves the opposite.

**The question tells a stranger nothing.** It is different each time, so it doesn't say which key it is, and a key has 256 random bits. Only who knows a key can ask, so nobody can use Flab to try keys or to make answers for a number of their own. Flab compares in constant time.

**An answer can't be used elsewhere.** The number makes it good for one question, and the port keeps a stranger from getting it from a Flab of yours on another port. The port that the page sees is always Flab's, because Flab refuses any other `Host`. So forwarding a port works if it has the same number on both sides, as before. A proxy on another port that replaces `Host` and `Origin` doesn't work any more. Only Flab's development server does that, and it tells its page the right port.

**A browser does more than the page asks for,** as [experiment 70](../experiments/0070-a-stranger-on-labs-port.md) shows. It repeats a request that had no answer when Flab ended, and it uses a kept connection to a stranger also when Flab has the port again. That is why the page sends a pass, why questions go without credentials, and why Flab closes each connection to the page's address after one answer.

### Who asked

**The way in decides who asked.** Nothing in a request can change it.

| Way in | Recorded as | What Flab knows |
| --- | --- | --- |
| A page, with a pass from the key it got by signing in | `person`, through `page` | Someone opened Flab's link in a browser, and the page didn't name a tool |
| The same, with the header `Flab-Claimed-Tool` | `tool` with a `claimed_name` | The page says that a tool wanted it. **The name is only a claim.** |
| A command | `account`, through `command` | It ran with your user account. It may be you, a script or an agent. |
| HTTP with Flab's token | `account`, through `api` | A program that can read your files |
| An agent's key ([0031](0031-operations-for-agents.md)) | `agent`, with its run, stage, visit and attempt | It has the key of that turn |
| Flab itself, such as your [automation at a time](0021-triggers-in-products.md#one-of-your-own) | `flab` | A time that a person set on Flab's page came. The conversation says which, and who set it |

- **What only the client says is in a field that starts with `claimed_`.**
- A request with a field such as `by` or `started_by` is refused, if it has content that Flab reads. The header is refused together with the token, because a program with the token has no tools.
- It is stored with the run, and work items say who created and changed them ([0032](0032-work-items-in-files.md)). [Trust](../architecture.md#trust) says where.
- It is optional everywhere. Records from before stay readable, and so do records from a newer Flab with a kind of asker that this one doesn't know. Flab then says nothing, rather than something wrong.
- **Permissions are checked in one place**, before the operation does anything, by who asks. An agent gets nothing there today.

## Who could get in

| Who | What stops them |
| --- | --- |
| A web page you visit | It can't read the file, the link or the key. The core checks `Host` and `Origin`. |
| A tool | Its host never reaches the API, and it has no access to the page's storage |
| Another user of this computer | Can't open the data folder, and sees only the name of a file. On Flab's port, while Flab isn't running, they hear questions that are worth nothing. What is left is under [Consequences](#consequences). |
| Someone who guesses | 256 random bits, for two minutes |
| Someone who reads the terminal or the browser's history later | The code was used or has expired |
| A program that you run | Nothing. It can read the token too. |

## Alternatives

| Option | Why not |
| --- | --- |
| **Signing in** | |
| A cookie | Goes to every port of `localhost` |
| The token in the address | Stays in the history, and never expires |
| The code in the query | Ends up in logs and in the referrer |
| The link as an argument of the browser | Other users can read it and be faster. [Jupyter](https://discourse.jupyter.org/t/i-cant-open-jupyter-in-my-browser/15306) also uses a file to hide its token. |
| Typing a code from the terminal | Safe, but one more step each time |
| Codes in the memory of `flab serve` | `flab open` would have to ask it, and a restart would sign everyone out |
| Only saying that a used link is used | A thief who was faster would keep the key |
| Sending the key once Flab has proved itself | A browser can repeat the request to whoever has the port next |
| The SHA-256 of the key in the question | Always the same, and anybody could have Flab answer for it |
| A key for one `flab serve` | Everybody would sign in again after each start |
| Signing each request | Protects a little more, with a lot more that has to be right |
| No key for a page on `localhost` | Every user of the computer and every such container could use Flab, and an agent would be taken for you |
| `flab` starts a server in the background and ends | It hides a process from the person ([0012](0012-record-before-acting.md)). What is behind a window can be seen, and ends with it. |
| `flab` takes another port for the browser if its own is taken | Signed-in pages belong to the port, so each would have to sign in again |
| A new host name for each start | The only way that also covers loading the page again, but no bookmark works and what the page stores is lost. Worth it if Flab is meant for computers with several users. |
| HTTPS with a certificate of Flab's own | A warning in the browser, or a root certificate in the system |
| **Who asked** | |
| A field in the request | Any client could write "a person" |
| `person` for commands | An agent has a shell, and would be recorded as a person |
| Looking at the parent process or the terminal | Easy to get wrong, and a program can start a terminal of its own |
| Only recording the way in | "Through the page" hides that a tool asked and not you |
| A key for each tool | The tool's frame never talks to the API. Its page does, so the page would hold every key anyway. |

## Consequences

- `xdg-open` opens the file with the program for HTML files. That is normally the browser. `FLAB_BROWSER` names another program.
- A browser installed as a snap can't read hidden folders such as `~/.local/share` ([bug 1959417](https://bugs.launchpad.net/ubuntu/+source/chromium-browser/+bug/1959417)). There you use the printed link. **Not tested.**
- Losing the database signs all pages out.
- Other users of the computer, and web pages that you visit, can load the files of the page and the tools. Ours are public. **Open:** your own tools may not be ([step 7](../plans/wave-3-extensions.md)).
- **Open:** if you load the page again while a stranger has Flab's port, its script can read the key and leave a service worker, which goes on answering for Flab's page and the [recovery screen](0105-the-recovery-screen.md) when Flab is back. We saw both in Chromium. On a computer that you share, don't load the page while Flab isn't running. If it looked odd, clear what the browser stores for `localhost`.
- **Open:** a request in the moment between Flab's end and the page noticing it can reach a stranger, with its content and a pass that is worth nothing by then. If the stranger answers it and keeps that connection, and Flab starts again within minutes, the browser can use the connection for more requests, and their pass counts. For that, the stranger has to take the port within milliseconds. Firefox makes the moment longer, because it repeats a `GET` in any case.
- **Open: in WebKit, a stranger needs no such moment.** A program that has Flab's port while Flab is down gets only the page's questions, and can keep the connection of one. Once Flab has the port again and has proved itself over a new connection, WebKit still sends a request with a pass over the connection that was kept, although that question went without credentials. The pass counts. We saw it in Playwright's WebKit ([experiment 84](../experiments/0084-what-the-tests-found-in-webkit.md)), and Safari has the same engine. A page can't choose the connection of a request.
- **In [Flab's window](0108-the-desktop-app.md#flab-behind-the-window) a stranger hears nothing.** The app holds the lock that shows whether Flab runs. The moment that Flab ends, it closes every connection of its windows and lets them reach nothing until Flab is back, and then it closes them all once more. So the points above about loading a page again and about a kept connection don't hold there. What remains: if a new Flab were up, and proved itself, before the app has noticed the end of the old one, a kept connection could still be used. The app notices within milliseconds, and starting Flab takes longer.
- A stranger can keep Flab from starting on its port, and make the page ask you to sign in.
- The API still takes the key itself in place of a pass. Whoever has it can make passes anyway.
- **Open:** there is no way yet to see or withdraw keys. An open stream of events also goes on after its key stopped working.
- **`person` isn't proof of a person.** A program of yours can read the page's key from the browser's profile, or open a link itself. Against that, only another user account helps.
- If two ask to cancel, the first one is recorded. At the very same moment, it can be either.
- Starting again with the same `key` returns the first run, with whoever started it first.

## See also

[Architecture, trust](../architecture.md#trust) · [Shared model, who asked](../model.md#rules) · [0014](0014-isolated-tools.md) · [0031](0031-operations-for-agents.md) · [Experiment 13](../experiments/0013-tools-in-firefox.md) · [Experiment 70](../experiments/0070-a-stranger-on-labs-port.md)
