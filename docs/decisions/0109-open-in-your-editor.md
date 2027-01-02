# 0109. Your editor opens with your press, and only one that runs nothing before you trust the folder

**Accepted** on 31 December 2026. Built for the folder of a conversation. No button opens a single file yet.

## Context

You want to look at what an agent made, and change it, in the editor that you know. Flab shows changes and has no editor of its own.

An agent wrote in that folder. It may have been talked into something by a text that it read, or the files are of a stranger. Many editors run what a folder brings along: tasks, plugins, settings that name programs. So "only open it" can run code that nobody looked at, outside of everything that the engine asks about.

And whoever says which program is started, and with what, can run anything with your account.

## Decision

**With a press in Flab's page, your editor opens the folder of a conversation, or a file in it, on the computer where Flab runs. Flab knows a few editors by name and starts no others.**

### Who can do it

**Only you, in Flab's own page.** A tool can't, an agent can't, an automation can't, and neither can the token, a script or a command in a terminal. There is no operation for it over MCP and no action that a tool could ask for. The page offers it only on its own surface: a press on something that a tool asked for, named or drew never leads here.

### Which editors

An editor is on the list if it runs nothing of a new folder before you trust it, if its documentation, or that of the editor that it is built from, says so, and if that is how it comes. As looked up on 31 December 2026:

| Editor | What a folder can run by itself | On the list |
| --- | --- | --- |
| **VS Code**, and its Insiders version | Nothing before you trust it. It opens a new folder in Restricted Mode and shows a banner with the choice to trust it, without a question first. Tasks, debugging, the folder's settings that could run something, and extensions that didn't say they are safe there are off until then ([documentation](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust), of 15 December 2026). | Yes |
| **VSCodium** | The same, as it is built from the same code. We found no other default, and no page of its own about it. | Yes |
| Zed | No settings, tasks, language servers or MCP servers of the project before you trust it ([documentation](https://zed.dev/docs/worktree-trust)). It asks Git about the folder before that. | Not yet |
| Cursor | It has the trust of VS Code, but switched off as it comes, so a task that begins as the folder opens runs without a question ([Oasis Security](https://www.oasis.security/blog/cursor-security-flaw)) | No |
| IntelliJ IDEA and the others of JetBrains | It asks for a project ([documentation](https://www.jetbrains.com/help/idea/project-security.html)). What holds for a single file isn't said, and a file and its folder [can't be opened together](https://www.jetbrains.com/help/idea/opening-files-from-command-line.html). | Not yet |
| Sublime Text, Kate | We found nothing that says what they run and whether they ask | No |
| Vim, Emacs, Helix and others in a terminal | They need a terminal, and Flab has none. Some also read settings out of the file that they open. | No |

**Zed isn't offered yet,** because it starts Git for a folder before you trust it, and this list keeps to editors that start nothing for it until then. It can come onto the list once it leaves that until you trusted the folder.

**A trusted folder covers all folders below it.** In VS Code, whoever trusts a folder also trusts everything inside it, now and later, so no banner comes for a folder in there. Private copies and the empty folders of conversations are in Flab's data folder, in `conversations/<id>/worktree` and `conversations/<id>/files`, and that is usually below `~/.local/share/flab`. The folders above it are `~/.local/share`, `~/.local` and your home folder. Few people trust the first two, but some trust their whole home folder. **Then each of these opens trusted, and what an agent wrote there can run as the folder opens.** Two things help: trust the folder with your projects and not your home folder, or move Flab's data out of it with `FLAB_DATA_DIR`. A conversation in your own repository opens trusted if you trust that repository or a folder above it, which is the usual case.

**Another editor is a row in the code,** with its source. Nobody can name a program or a path: not in the settings, not in a request, not in a repository.

### Which one is yours

- **`editor` in `settings.json`** of the data folder is one of `vscode`, `vscode-insiders` and `vscodium`. Only you set it, on Flab's page, as every other setting there ([0102](0102-first-start-without-a-tour.md#settings-in-one-step)).
- **Without it, it is the first one of the list that is there.**
- **One that you chose and that isn't there is said.** So is one that is only [where its program doesn't count](#where-the-program-is-found). Flab doesn't take another one in its place.
- **Whoever can write that file can choose among these,** and nothing more. An agent that works with your account can write it. A repository, a product and a private copy have no such setting.

### Where the program is found

At each press, in the folders of `PATH` that are written in full, but not in a folder where agents work:

- the folder that is opened,
- the repositories that Flab knows, which are those in `settings.json` and your Flab repository,
- Flab's data folder, where the private copies are.

A link that leads into one of them doesn't count either. The editor gets a `PATH` without these folders. The program has to have the name of its editor where its links end, because a `code` in `PATH` can be a link to another editor.

### Which folder and which file

The page names the conversation and, for a file, its path inside the folder. The core knows the folder. A full path isn't taken.

| | What happens |
| --- | --- |
| A full path, or one with `.` or `..` | Refused |
| A link that leads out of the folder | Refused |
| A link that stays inside | Opens what it leads to |
| A file that is gone | "There is no file … in this folder any more" |
| A folder, a pipe or another thing that isn't a file | Refused |
| A file whose name ends with `.code-workspace`, in small or capital letters, also behind a link with another name | Refused. VS Code would open the folders that the file names, or another computer, in place of the file. |
| A private copy that was removed | Said, with the day |
| A conversation or a copy that is being removed | Refused |
| A folder that is gone, or that can't be read | Said, and these are two different sentences |
| A link in place of the private copy | Refused |
| A name that begins with `-` | Opens. The editor gets full paths, and those begin with `/`. |
| A line break or `:12` in the name | Opens. The path is one argument, and these editors take a path that exists as it is. |
| A name that isn't UTF-8 | Refused with that reason. The page can't write such a name, and the folder opens. |

Flab looks at all of this again directly before it starts the editor, and refuses if something else is there by then.

A file opens together with its folder, so that it falls under the trust of that folder and not under that of whatever window is open.

### How it is started

- **Without a shell,** as the found program with one or two full paths.
- **With few variables:** those of your account, your language and your desktop, and the address of your SSH agent, because the editor may stay your only one for hours and has to reach your Git host. Nothing of Flab, of an engine or of Git goes along. `PATH` loses the folders that aren't trusted above, and a variable that points into the opened folder is left out, because an agent could write what is there. Only `HOME` always goes along.
- **In `/`,** where no folder of an agent can put something in its way.
- **It is yours from then on.** It has no pipe to Flab and a process group of its own, and Flab never stops it. So it stays when you end Flab with Ctrl-C or close its terminal. It doesn't stay if Flab runs as a service of systemd, which by default ends all that belongs to a service, as it would [the runners](0012-record-before-acting.md).
- **If it can't start, or ends with an error within two seconds,** you read that with the reason. An editor that is still there after that, or that handed the folder to its open window, counts as opened. Flab doesn't see its window.

### Where the page is

**Flab can't tell for certain that you sit at the computer where it runs.** It listens only there, but a forwarded port, as with `ssh -L`, looks the same. So Flab refuses where it has no desktop, over SSH and in WSL, and says that it is the computer that it runs on. If it has a desktop and you are elsewhere, the editor opens there.

### What the page calls

| Call | Answer |
| --- | --- |
| `GET /api/editors` | `{"editors": [{"id": "vscodium", "name": "VSCodium"}], "usual": "vscodium", "problem": null}`. `usual` is the one that opens. If none can, `problem` says why, as a sentence for the person. Starts nothing. |
| `POST /api/conversations/{id}/open-in-editor` with `{"editor": "vscodium"}`, and `"file": "src/a.rs"` for a file. `editor` is the one that the button named, so a setting that changes meanwhile opens no other one. An id that isn't in the list is refused. Without it, the one of the settings opens | `{"editor": "VSCodium", "file": null}` once the editor is there, which can take two seconds. Otherwise `{"error": "…"}` with a sentence for the person. |
| `POST /api/ready/setting` with `{"name": "editor", "value": "vscodium"}`, or `"usual": true` in place of `value` | As for every setting, with what it takes to undo it |

The page calls the second one only from a button of its own, and never in answer to a message from the frame of a tool.

### The button

It stands at the right end of the title of a conversation and names the editor that opens, "Open in VSCodium". One press opens the folder. The button says that it opens and that it opened, and a failure stands below it with the reason.

- **Only a press that was meant for it counts,** as for every button beside a tool ([0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)): not in the first half second after it appeared, moved or came to mean something else, not a click of a script, and not the second click of a double click, because the first one can have closed what lay above the button. A key that you hold counts once. If the keyboard was in the tool before, the first key only says that you are here, and the button says "Press again" until the keyboard goes elsewhere. No command and no shortcut opens an editor.
- **No tool is told of it.** What the button says lies over the tool, because one that got lower would know that there is something to say. In Chromium a tool can still ask the browser whether something covers it, and so notice that a line is there. It doesn't learn what the line says, which editor is meant or which folder. The preview of a tool has no such button.
- **If an editor is there and can't open,** a small button in the same place says why. If your computer has none, only the menu of the conversation says so, because you may want none.

"Your editor" in Settings, under "Appearance", chooses among those that are there. "The first one that is there" is the usual one.

**With a folder that Flab made, a line below the button says:** "If your editor trusts your home folder, it trusts this copy too, and what the agent wrote can run." For an empty folder, it says "this folder" in place of "this copy". With a folder of your own there is no such line. Flab can't prevent that: [VS Code's page on Workspace Trust](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust), of 15 December 2026, says that the trust of a folder covers those below it, and we found no way there to open one of them restricted anyway.

The line is there before the first press, without a mouse and also on a phone. It asks nothing and holds no press up. It can cover the beginning of a short conversation, so "Hide" puts it away until the page is loaded again, and nobody has to give it up for good to read what is below it. "Don't show again" puts it away for this browser, for whoever opens these folders all day. Both count only after the line has stood still, as the button does, so that a click that was meant for the tool puts nothing away. After a key, the keyboard goes to the button for the editor, which waits again then, so that a second `Enter` opens nothing. The sentence then stays in the description of the button and in "About this conversation".

## Alternatives

| Option | Why not |
| --- | --- |
| A command of your own in the settings | An agent with your account could write it, and your next press would run it. It would also bring in every editor that asks nothing. |
| `$VISUAL` or `$EDITOR` | Nearly always an editor for the terminal, and any program |
| `xdg-open` | It starts whatever is registered for the type of a file. For a script or a `.desktop` file, that can be to run it. |
| Links such as `vscode://file/…` | The browser asks each time, Flab's own window opens only web pages, and a tool could show the same link |
| Ask in Flab before each opening | These editors hold everything back until you trust the folder, and know what they would run ([no question twice](../security.md#walls-before-questions)) |
| Offer the others with a warning | Nobody can judge that warning |
| Switch off what an editor runs, with its options | They differ by version, and an option that is gone is a hole that nobody sees |
| Open only the file | Then it falls under the trust of the window that is open |

## Consequences

- **A trust lasts.** Whoever trusts the folder of a conversation once also trusts what an agent writes there later. Whoever trusts a folder above, or everything, sees no banner for a copy ([above](#which-editors)). That is a setting of the editor, and Flab doesn't read it.
- **What you installed in your editor runs,** as always: extensions that say that they are safe in Restricted Mode.
- **A `code` that you put in place yourself** and that starts another editor is started as VS Code. Flab goes by the name.
- **Between the last look and the opening a file can change,** also into a link that leads elsewhere. That is the moment that the editor needs to start. Then it shows another file of yours, to you. If you set up your editor so that it sends what it opens to a service, such as one that completes code, that file goes there too.
- **What only your login shell sets may be missing** in the editor, such as a proxy or `JAVA_HOME`, even if Flab has it. Start the editor yourself if you need it there. One that is already open keeps what it had.
- **An editor in a folder where agents work** isn't found. If one of your repositories is your home folder, that is so for everything in `~/.local/bin`. If you chose that editor, or if there is no other, Flab says where it is and why it doesn't start it. If you chose none and there is another one, that one opens, and the answer names it.
- **Nothing is recorded,** because nothing of Flab changes.
- **Only Linux for now.** On macOS the editors aren't in `PATH` by themselves, and Flab doesn't tell there whether it has a desktop.
- **Not tried with a real editor yet.** The tests use a program that writes down how it was started.

## See also

[Security](../security.md) · [0008](0008-one-runner-per-run.md) · [0055](0055-where-a-conversation-works.md) · [0102](0102-first-start-without-a-tour.md) · [0108](0108-the-desktop-app.md)
