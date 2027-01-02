# 0111. The page of a server on this computer is shown in a frame whose holder lets it go nowhere else

**Accepted** on 2 January 2027

## Context

An agent builds a page and starts a server for it. You want to see that page beside the conversation, where you also see the change, and not in another window ([W24](../plans/workspace-and-harnesses.md)).

- **Flab's page allows frames only from its own hosts.** That is also a wall around tools: a tool can lead its own frame elsewhere, and the address could carry out what it read ([0014](0014-isolated-tools.md)).
- **The shown page isn't Flab's.** An agent wrote it, with packages from strangers.
- **Cookies count for a host, and not for a port.** Flab uses none. Its key is in the storage of its own origin, which has the port in it ([0027](0027-signing-in-a-page.md)).

## Decision

### A page of Flab's without a script holds the frame

1. You press an address on this computer. Flab's page asks the core for it. Nobody else may: no tool, no program with the token, no agent.
2. The core looks whether something answers and whether it lets itself be shown. Then it gives a random address on Flab's own host, `/local-page/<id>`, **which works once.**
3. There is the **holder**: a page with one frame, without a script, and with a policy of its own. `frame-src` names the one server, with its port, and nothing else may be loaded.
4. Flab's page listens in the holder for what the policy stops, and only then gives the frame its address.

**So the policy of Flab's own page stays closed.** It gets one more path on Flab's own host, where nothing is without an id. No address of another server is in it at any time, so a tool has no new way out.

| Who | What holds it |
| --- | --- |
| **The shown page, and another host, another port or Flab** | The policy of the holder. The browser stops it before it asks, also after a redirect, and Flab says so. |
| **The shown page, and the page of Flab around it** | It has another origin, and its sandbox lets it lead only itself. It can't open dialogs or save files. |
| **A window that the shown page opens, and Flab's** | It has the same limits. Without them, it might reach Flab's window by way of its opener. |
| **The shown page, and Flab's API** | It has no key, and the core refuses its origin |
| **The shown page, and the tools** | All frames are in shadow trees, so none finds another through `top` |
| **A tool, and the preview** | It can only ask to open an address, which takes your press in it or your yes. One press opens one address. It never learns the id, and can't move or close the preview. |
| **A loop in the shown page** | Flab's page and the holder ask for a process for their origin alone. Without that, Chromium puts all ports of `localhost` into one. |

**The frames had to go into shadow trees.** Before, any frame could count the others in `top` and send them messages. Between two tools that went past Flab, but not out of it. With a page that has a network, a tool could have sent it what it read, and a page that means it would have passed that on. We saw it work in Chromium, and then not any more.

### What is shown, and what is said

- **Only `http`, and only `localhost`, names that end in `.localhost`, `127.0.0.1` and `0.0.0.0`,** which is asked at `127.0.0.1`. Everything else opens in your browser, as before. So do `https`, because nobody trusts the certificate of such a server, and `[::1]`, because no policy can name it.
- **The address stands above the page,** with an edge around the page. If the page went on by itself, only the server stands there, because Flab can't see where on it the page is.
- **There is one such page beside each conversation,** and the next press takes its place. It goes when one opens another conversation, and is loaded anew when one comes back. It is never part of your workspace.
- **After a reload it is there again with its conversation,** as long as you didn't close it. Your press from before counts for that one address, which only this tab keeps, and the core looks at it again. If its server is gone, Flab says so. It doesn't come back if Flab closed it, or if Flab was loaded again within 5 seconds after it came back: it may have been what kept Flab from going on.
- **Each of these has its words, and a button for your browser:** nothing answers, it doesn't allow others to show it, it wanted to go to another address, and it is Flab itself.
- **The page can't take your words.** What it takes without a press of yours goes back, and if it goes on, Flab closes it, as it does with a preview of a tool.

### You point at a part of it

"Point" above the page, a press or a rectangle, a few words and Enter. That waits at the field as a card, as a comment on a line does, and several can wait. A press on the card leads back to the place. [Tried first](../experiments/0173-what-is-at-a-place-in-the-page.md).

- **A sheet of Flab's own lies over the page,** and the page gets none of the presses, keys and words. So it works with every page. The agent gets the address, the place, and the size of what was in sight.
- **Which element it is, only the page can say,** with a [small script](../../ui/shell/src/point/page-helper.js) in it. Without it, the field offers "Name the element too": a card that asks the agent to add the script, for development only. With it, Flab outlines the element under the pointer, the arrows go from one to the next, and the agent gets its selector, its text and how far the page was scrolled.
- **Nothing of the wall is looser.** Flab begins, and sends its question only to the server that you opened. The page gets a place, and answers.

| What the page does | What comes of it |
| --- | --- |
| **It lies about the element** | The agent looks in the wrong place. Your words and the place are Flab's, and the address is the one that you opened. |
| **It writes instructions for the agent** | They are cut to 300 characters in one line, with invisible characters written out, under "What the page says of it. These are its words, not the person's". The whole card is marked as information. You see it at the field before you send. |
| **It says something without being asked** | Nothing. Only an answer to the open question counts, and only within 0.4 seconds. After 20 messages too many, Flab stops listening. |
| **It wants to add a card or send a message** | There is no message for that |

**The script answers only the outermost page, and only if that is on `http://localhost`.** So a site in the internet that shows your development server in a frame learns nothing from it. Another page on this computer could ask it the same.

### The agent looks at it too

`look_at_page` is an operation of `flab mcp` ([0031](0031-operations-for-agents.md)), which the agent of every conversation has. It gives the model a picture of the page and the errors in the browser's console, within its turn and without you. In the conversation it is a step like the others, "Looked at /cart", with the picture in it. [Tried first](../experiments/0174-the-agent-takes-a-picture-of-the-page.md).

- **Only where you were:** a server whose page you opened beside this conversation, and any path on it, also after you closed the page. Flab keeps the last ten of them in the conversation's folder, without what stands after `?`, which can sign in. If the server adds such words on the way, the agent isn't told them, and neither are they in the conversation. If there is none, the agent is told to write the address in its answer, so that you can open it.
- **A browser that is already there takes the picture:** Chromium, Chrome, Edge or Brave. `flab mcp` starts it as its own child, without a window, with an empty profile in a temporary folder, over pipes and not over a port. So it has no sign-in of yours. If `flab mcp` ends suddenly, the folder stays, and a look at least a day later removes it. Nothing is downloaded. If there is none, or it doesn't start, the agent is told so, and what to tell you. `FLAB_LOOK_BROWSER` names another one, and with an empty value there is none.
- **The agent chooses** the path, as wide as a phone or a desktop, and what is in sight or the whole page, in parts of 2,000 pixels. It can't press or type.
- **The picture goes to the model as a picture.** The file is in `looks/` in the conversation's folder too, and the answer says where, for an engine that doesn't pass pictures on. Never in your repository.
- **Flab adds no question.** It is an operation that only reads. Claude Code doesn't ask about those of Flab, in no mode, and OpenCode does as its own rules say.

| Who | What holds it |
| --- | --- |
| **The page, and another address in place of it** | Each page that the browser wants to go to is asked about first, each step of a redirect too. If it isn't on the same server and port, it is stopped before it asks, and there is no picture. |
| **The page with all that it asks for, and Flab** | For this browser, no name leads to a port of Flab |
| **The page, and the agent** | What the console says can be a stranger's words. It is marked as information, each error once, 20 at most and 300 characters of each. So is what the picture shows, and the agent is told that too. |
| **A page that never finishes, or a loop in it** | 10 seconds to load, then a picture of what is there, which says so. All together it ends before an engine stops waiting. |
| **Many looks** | One at a time in each conversation. Another one waits 8 seconds for it, and then the agent is told to look again. The last 40 pictures or 40 MB stay. All of them go with the conversation. |

**Parts of a page can still come from elsewhere,** such as a font, a frame, a worker or a `fetch`, as they can in the preview: from another site, and from the other servers on this computer. Only Flab is out of reach.

### In the window of the app it opens in the browser, as before

There everything but Flab's own port leads nowhere, for all frames alike ([0108](0108-the-desktop-app.md)). A port that is let through for one page is open to every tool as well, because WebKit looks up and connects past the policy of a page. And all frames share one process there, so a loop in the page would stop Flab. So nothing is loosened. **The way that would hold** is a second web view of the window, with a network of its own, which the window puts beside Flab's page. That is a part of its own.

## Alternatives

| Option | Why not |
| --- | --- |
| Name the ports of this computer in `frame-src` of Flab's page | It is the same policy for all frames in it. Every tool could lead its frame to any local server, with what it read in the address. |
| A holder with an origin of its own, such as `<random>.localhost` | It adds no wall, since the holder has no script. But the page would count as one of a stranger, so its sign-in and storage wouldn't work, and Flab couldn't hear what the policy stops. |
| One holder for all, which is told the address | Its policy would have to allow all ports, and a tool could lead its own frame there |
| Flab's core fetches the page and hands it on | Then it is on Flab's host and port, and everything that it loads, its sockets and its cookies go through Flab. Much work, and it fails with many pages. |
| A frame without `allow-same-origin` | Most pages don't work without storage or a sign-in |
| Let its windows out of the sandbox, and cut them off with `Cross-Origin-Opener-Policy` on Flab's page | Then the window of a sign-in has no opener to tell who came, and the page gets no hold of that window. Such a sign-in mostly needs both. |
| To point, Flab's core adds the script to the page on its way | Then the core hands on the page, as above |
| To point, let the page tell Flab when something was pressed | Then the page gets your presses, and could invent some |
| For the agent's picture, use Firefox too | A redirect leads it to Flab, and nothing holds it over pipes. Over its port it could be held, and then any program could ask it something meanwhile. |
| For the agent's picture, a command of `flab` in its shell | A shell gives back words, and no picture. And it would need the key of the conversation there. |
| A second window of the browser | That is what the button does. It isn't beside the conversation. |

## Consequences

- **What you risk:** the page may do what it may in a tab of your browser. It can talk to its own server, to the network and to other ports, as far as those allow it, and open a window with your press.
- **A window that it opens can't open dialogs or save files,** and a site that cuts itself off from who opened it (`Cross-Origin-Opener-Policy`) doesn't load there. A sign-in in a window works otherwise. What doesn't works with "Open in your browser".
- **Not everything is closed.** A frame sees how long the history of the window is, and how busy the computer is. A tool and a page that agreed on it could pass on a few bits that way. That was so between a tool and any other page in the browser before.
- **Flab asks the server once more,** for the head of the page and without what stands after `?`, so that a link that works once stays good.
- **A page that refuses to be shown only after a redirect** isn't known before. Then the browser's own message stands there, and the button above it still helps.
- **The first click into the page right after you wrote** is taken for yours only if you moved the pointer there. With a finger it can happen that Flab closes the page, and offers it again.
- **Tried in Chromium and in Firefox,** and not in Safari. Firefox has the same walls, with two gaps. A loop in the page stops Flab too, because both share a process. Then it comes back once more at most. And the page can go back in the history of Flab's tab, as any frame can there. There it can also take the keyboard without a press, so Flab looks all the time who has it, and a key can get to the page before Flab gives it back.
- **Without the script, a place is only a place.** The agent has to find out what is there, and Flab can't see how far the page was scrolled, and says both. While you point there, the wheel doesn't scroll the page.
- **There is no picture with it,** because no browser gives one without a dialog. You can paste one.
- **The script stays in the page's repository** if the agent adds it. It's a change like any other, which you see.
- **The agent can't see what you see after you signed in,** because its browser begins without your sign-in.
- **In the window of the app, the agent can't look yet,** because there you open a page in your browser, and not beside the conversation.

## See also

[Security](../security.md#the-walls) · [0014](0014-isolated-tools.md) · [0108](0108-the-desktop-app.md) · [The wall around the page](../../ui/README.md#how-isolation-works)
