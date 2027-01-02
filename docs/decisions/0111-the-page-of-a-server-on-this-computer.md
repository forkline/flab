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
| **The shown page, and Flab's API** | It has no key, and the core refuses its origin |
| **The shown page, and the tools** | All frames are in shadow trees, so none finds another through `top` |
| **A tool, and the preview** | It can only ask to open an address, which takes your press in it or your yes. It never learns the id, and can't move or close the preview. |
| **A loop in the shown page** | Flab's page and the holder ask for a process for their origin alone. Without that, Chromium puts all ports of `localhost` into one. |

**The frames had to go into shadow trees.** Before, any frame could count the others in `top` and send them messages. Between two tools that went past Flab, but not out of it. With a page that has a network, a tool could have sent it what it read, and a page that means it would have passed that on. We saw it work in Chromium, and then not any more.

### What is shown, and what is said

- **Only `http`, and only `localhost`, names that end in `.localhost`, `127.0.0.1` and `0.0.0.0`,** which is asked at `127.0.0.1`. Everything else opens in your browser, as before. So do `https`, because nobody trusts the certificate of such a server, and `[::1]`, because no policy can name it.
- **The address stands above the page,** with an edge around the page. If the page went on by itself, only the server stands there, because Flab can't see where on it the page is.
- **There is one such page beside each conversation,** and the next press takes its place. It goes when one opens another conversation, and is loaded anew when one comes back. It isn't kept over a reload, and never part of your workspace.
- **Each of these has its words, and a button for your browser:** nothing answers, it doesn't allow others to show it, it wanted to go to another address, and it is Flab itself.
- **The page can't take your words.** If it takes the keyboard while you write, Flab closes it, as it does with a preview of a tool.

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
| A second window of the browser | That is what the button does. It isn't beside the conversation. |

## Consequences

- **What you risk:** the page may do what it may in a tab of your browser. It can talk to its own server, to the network and to other ports, as far as those allow it, and open a window with your press.
- **Not everything is closed.** A frame sees how long the history of the window is, and how busy the computer is. A tool and a page that agreed on it could pass on a few bits that way. That was so between a tool and any other page in the browser before.
- **Flab asks the server once more,** for the head of the page and without what stands after `?`, so that a link that works once stays good.
- **A page that refuses to be shown only after a redirect** isn't known before. Then the browser's own message stands there, and the button above it still helps.
- **The first click into the page right after you wrote** is taken for yours only if you moved the pointer there. With a finger it can happen that Flab closes the page, and offers it again.
- **Tried in Chromium.** Firefox and Safari have the same walls by their standards, apart from the process, but nobody has measured them.
- **Pointing at a part of the page (W25) isn't possible from outside,** because nobody looks into a page of another origin. The page has to help, with a script that its server adds. In a web view of the window, Flab could do it.
- **The agent looks too (W26) doesn't need this frame.** It can open the same address in a browser of its own, which begins without your sign-in.

## See also

[Security](../security.md#the-walls) · [0014](0014-isolated-tools.md) · [0108](0108-the-desktop-app.md) · [The wall around the page](../../ui/README.md#how-isolation-works)
