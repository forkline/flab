# 0105. The recovery screen is plain HTML from the core, with a key that goes in each form

**Accepted** on 25 December 2026 · Says what the one built-in screen of [0002](0002-small-core.md) is

## Context

A broken tool, theme, workspace or page must not keep you from your work. The screen for that case can answer questions and allow commands, so it counts as much as Flab's page. It can't use anything that may be the broken thing: no script, no tool, no theme file, no extension, no `ui` folder.

Flab's page [signs in](0027-signing-in-a-page.md) with a key in `localStorage`, which only a script can read. A cookie goes to every port of `localhost`.

## Decision

**The core writes plain HTML at `http://localhost:<port>/recovery`.** No script, one style sheet in the page, light and dark as the system says.

### Signing in

- **The key is in a hidden field of each form,** and nowhere else in the browser. No cookie, no storage, and nothing in an address: every screen and every action is a `POST`. `GET` shows only the form to sign in.
- **It is a key of its own.** The API doesn't know it, and it ends when `flab serve` ends. The key of Flab's page never appears in this screen's HTML. So what leaks from one page isn't worth the other.
- **It counts as long as the page's key that it stands for.** A link used twice ends it, as for the page.
- **Two ways in.** Paste the link of `flab open --no-browser`, which is used up as always. Or press the link on Flab's page, which takes a pass of the page along in a form, also if the page couldn't start. The page sends it only after Flab [proved that it is there](0027-signing-in-a-page.md#before-the-page-sends-anything).

### What it takes

A form is taken only if `Origin` is exactly Flab's own, and `Host` too. `null`, which a tool's frame says, is refused. No frame can hold the screen. Flab's page may send forms to `/recovery` and nowhere else (`form-action`), and tools may send none.

Pages with forms have `Referrer-Policy: same-origin`, not `no-referrer`: with `no-referrer`, a browser sends `Origin: null` with its own forms, and Flab would have to accept that. Nothing goes to another origin either way, and no address holds a secret.

**A button says what was on the screen.** An answer names the question and a hash of all that was shown; "Stop" names the turn. If something is different by then, or it was pressed twice, nothing is done and the screen shows what is there now.

### What is there

What needs you, runs that go on or wait, conversations that work, what failed, all runs with their evidence as text, and your extensions and workspaces. Lists have a limit and a next page.

**What an engine asks for is shown whole:** the command, its folder, the changes to files as the page draws them, and everything else that the engine sent. The answers come after it. A question of more than 1 MB is not shown and can't be allowed here, and a conversation that asks a lot shows the rest when you have answered the first ones.

**An answer can't be pressed in the first 0.7 seconds of a screen.** The next question can come to where the last one was, and the second press of a double click would answer it.

**A shared repository mustn't hold the screen up.** What is no plain file isn't read, which a link to a pipe or to `/dev/zero` leads to. Files have a largest size, and lists of mistakes and files are cut, with a word about how many more there are.

**Not offered, because it can't be done safely without a script.** The screen says where it is done instead.

| Not here | Why |
| --- | --- |
| "Allow here", for the whole conversation | Nothing can tell that somebody read what it means ([0055](0055-where-a-conversation-works.md#what-the-same-means)) |
| Answering a form, only skipping it | It needs the page's form, which checks each field |
| A yes to a tool's command or a connection | It needs the difference and the files that [0016](0016-named-commands.md#you-allow-a-command-with-its-content) shows |
| Agents that run elsewhere | Asking them runs connectors, which may be what is broken |

### Off

**A tool, a connector or a workspace can be off,** in `off.json` in Flab's data folder. It is only yours ([0101](0101-shared-and-yours.md)): a tool that is broken for you can work for a colleague, and nothing in Git changes. A tool that is off isn't built, served or run. A connector of yours that is off doesn't hand its connections to Flab's own of that name. Flab's page says in its place that it is off.

**Its last change** is shown with a `git` command that goes back to before it, which you run. Flab changes nothing in your repository here. The name in it comes from whoever shares the repository, so there is no command if it has a character that doesn't show or a `\`, which fish reads in quotes as well.

**`flab serve --safe`** loads only Flab's own tools, connectors, themes and workspaces. Flab's page and this screen say so. As with one that is off, a connection of a connector of yours doesn't go to Flab's own of that name.

## Alternatives

| Option | Why not |
| --- | --- |
| A cookie for `/recovery` | Goes to every port of `localhost`, and with a form from another port |
| The key or a code in the address | Stays in the history |
| The page's own key in the forms | A second place for a key that the API accepts |
| HTTP sign-in of the browser | A dialog to type a secret into, which the browser then sends with every request |
| Off in the Flab repository | It would turn a tool off for everybody, and need a commit |
| Flab runs the `git` command | A change that nobody asked for in detail, in a repository that may be in a bad state |

## Consequences

- Reloading the first screen after signing in with a link asks for a new link, because the reload uses the link again. "Look again" doesn't.
- After `flab serve` starts again, the screen asks you to sign in again.
- A program that runs as you can get in as it can get to Flab's page ([0027](0027-signing-in-a-page.md)).
- A screen that stays open can be used as long as Flab runs and the page's key counts, which is up to 30 days. That is no more than Flab's page has.
- If `off.json` can't be read, nothing is off, and the screen says so. Being off is for what is broken. It doesn't keep out what is hostile.
- A program that had Flab's port before can leave a service worker in the browser, which then answers in place of this screen, as of Flab's page. See the open points of [0027](0027-signing-in-a-page.md).
- Each screen of extensions reads all of them again. 3,000 small ones take a third of a second, and thousands of large files would take longer.
- It was tried in Chromium only.

## See also

[Architecture](../architecture.md#trust) · [Step 19](../plans/wave-5-living-in-it.md#step-19-recovery-screen)
