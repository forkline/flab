# 0109. Your editor opens with your press, and only an editor that asks before a folder runs something

**Accepted** on 31 December 2026. The core is built. The button in the page isn't.

## Context

You want to look at what an agent made, and change it, in the editor that you know. Flab shows changes and has no editor of its own.

An agent wrote in that folder. It may have been talked into something by a text that it read, or the files are of a stranger. Many editors run what a folder brings along: tasks, plugins, settings that name programs. So "only open it" can run code that nobody looked at, outside of everything that the engine asks about.

And whoever says which program is started, and with what, can run anything with your account.

## Decision

**With a press in Flab's page, your editor opens the folder of a conversation, or a file in it, on the computer where Flab runs. Flab knows a few editors by name and starts no others.**

### Who can do it

**Only you, in Flab's own page.** A tool can't, an agent can't, an automation can't, and neither can the token, a script or a command in a terminal. There is no operation for it over MCP and no action that a tool could ask for. The page offers it only on its own surface: a press on something that a tool asked for, named or drew never leads here.

### Which editors

An editor is on the list if its own documentation says that it asks before anything of a new folder runs, and if that is how it comes. As looked up on 31 December 2026:

| Editor | What a folder can run by itself | On the list |
| --- | --- | --- |
| **VS Code**, and its Insiders version | Nothing before you trust it. It opens in Restricted Mode, without tasks, debugging, the folder's settings that could run something, and extensions that didn't say they are safe there ([documentation](https://code.visualstudio.com/docs/editing/workspaces/workspace-trust)). | Yes |
| **VSCodium** | The same, as it is built from the same code. We found no other default, and no page that says so. | Yes |
| **Zed** | Nothing before you trust it: no settings, tasks, language servers or MCP servers of the project ([documentation](https://zed.dev/docs/worktree-trust)) | Yes |
| Cursor | It has the trust of VS Code, but switched off as it comes, so a task that begins as the folder opens runs without a question ([Oasis Security](https://www.oasis.security/blog/cursor-security-flaw)) | No |
| IntelliJ IDEA and the others of JetBrains | It asks for a project ([documentation](https://www.jetbrains.com/help/idea/project-security.html)). What holds for a single file isn't said, and a file and its folder [can't be opened together](https://www.jetbrains.com/help/idea/opening-files-from-command-line.html). | Not yet |
| Sublime Text, Kate | We found nothing that says what they run and whether they ask | No |
| Vim, Emacs, Helix and others in a terminal | They need a terminal, and Flab has none. Some also read settings out of the file that they open. | No |

**Another editor is a row in the code,** with its source. Nobody can name a program or a path: not in the settings, not in a request, not in a repository.

### Which one is yours

- **`editor` in `settings.json`** of the data folder is one of `vscode`, `vscode-insiders`, `vscodium` and `zed`. Only you set it, on Flab's page, as every other setting there ([0102](0102-first-start-without-a-tour.md#settings-in-one-step)).
- **Without it, it is the first one of the list that is there.**
- **One that you chose and that isn't there is said.** Flab doesn't take another one in its place.
- **Whoever can write that file can choose among these,** and nothing more. An agent that works with your account can write it. A repository, a product and a private copy have no such setting.

### Where the program is found

At each press, in the folders of `PATH` that are written in full. Not in the folder that is opened, and not in Flab's data folder, where the private copies are, also when a link leads there. The program has to have the name of its editor where its links end, because a `code` in `PATH` can be a link to another editor. `zed` is also the name of a service of ZFS, so there Zed's own program has to be beside it.

### Which folder and which file

The page names the conversation and, for a file, its path inside the folder. The core knows the folder. A full path isn't taken.

| | What happens |
| --- | --- |
| A full path, or one with `.` or `..` | Refused |
| A link that leads out of the folder | Refused |
| A link that stays inside | Opens what it leads to |
| A file that is gone | "There is no file … in this folder any more" |
| A folder, a pipe or another thing that isn't a file | Refused |
| A private copy that was removed | Said, with the day |
| A folder that is gone, or that can't be read | Said, and these are two different sentences |
| A link in place of the private copy | Refused |
| A name that begins with `-` | Opens. The editor gets full paths, and those begin with `/`. |
| A line break or `:12` in the name | Opens. The path is one argument, and these editors take a path that exists as it is. |
| A name that isn't UTF-8 | Refused with that reason. The page can't write such a name, and the folder opens. |

A file opens together with its folder, so that it falls under the trust of that folder and not under that of whatever window is open.

### How it is started

- **Without a shell,** as the found program with one or two full paths.
- **With few variables:** those of your account, your language and your desktop, and the address of your SSH agent, because the editor may stay your only one for hours and has to reach your Git host. Nothing of Flab, of an engine or of Git goes along. `PATH` loses the folders that aren't trusted above, and a variable that points into the opened folder is left out.
- **In `/`,** where no folder of an agent can put something in its way.
- **It is yours from then on.** It has no pipe to Flab and a process group of its own. It stays when Flab ends, and Flab never stops it.
- **If it can't start, or ends with an error within two seconds,** you read that with the reason. An editor that is still there after that, or that handed the folder to its open window, counts as opened. Flab doesn't see its window.

### Where the page is

**Flab can't tell for certain that you sit at the computer where it runs.** It listens only there, but a forwarded port, as with `ssh -L`, looks the same. So Flab refuses where it has no desktop, over SSH and in WSL, and says that it is the computer that it runs on. If it has a desktop and you are elsewhere, the editor opens there.

### What the page calls

| Call | Answer |
| --- | --- |
| `GET /api/editors` | `{"editors": [{"id": "zed", "name": "Zed"}], "usual": "zed", "problem": null}`. `usual` is the one that opens. If none can, `problem` says why, as a sentence for the person. Starts nothing. |
| `POST /api/conversations/{id}/open-in-editor` with `{}`, or `{"file": "src/a.rs"}` | `{"editor": "Zed", "file": null}` once the editor is there, which can take two seconds. Otherwise `{"error": "…"}` with a sentence for the person. |
| `POST /api/ready/setting` with `{"name": "editor", "value": "zed"}`, or `"usual": true` in place of `value` | As for every setting, with what it takes to undo it |

The page calls the second one only from a button of its own, and never in answer to a message from the frame of a tool.

## Alternatives

| Option | Why not |
| --- | --- |
| A command of your own in the settings | An agent with your account could write it, and your next press would run it. It would also bring in every editor that asks nothing. |
| `$VISUAL` or `$EDITOR` | Nearly always an editor for the terminal, and any program |
| `xdg-open` | It starts whatever is registered for the type of a file. For a script or a `.desktop` file, that can be to run it. |
| Links such as `vscode://file/…` | The browser asks each time, Flab's own window opens only web pages, and a tool could show the same link |
| Ask in Flab before each opening | These editors ask themselves, and know what they would run ([no question twice](../security.md#walls-before-questions)) |
| Offer the others with a warning | Nobody can judge that warning |
| Switch off what an editor runs, with its options | They differ by version, and an option that is gone is a hole that nobody sees |
| Open only the file | Then it falls under the trust of the window that is open |

## Consequences

- **A trust lasts.** Whoever trusts the folder of a conversation once also trusts what an agent writes there later. Whoever trusts a folder above, or everything, isn't asked for any copy. That is a setting of the editor, and Flab doesn't read it.
- **What you installed in your editor runs,** as always: extensions that say that they are safe in Restricted Mode, and your own language servers in Zed.
- **A `code` that you put in place yourself** and that starts another editor is started as VS Code. Flab goes by the name.
- **Between the look and the opening a file can change,** also into a link that leads elsewhere. Then the editor shows another file of yours, to you. It sends it nowhere.
- **An editor in a folder that you opened** isn't found, such as `~/.local/bin/zed` for a conversation in your home folder. Flab says so.
- **Nothing is recorded,** because nothing of Flab changes.
- **Only Linux for now.** On macOS the editors aren't in `PATH` by themselves, and Flab doesn't tell there whether it has a desktop.
- **Not tried with a real editor yet.** The tests use a program that writes down how it was started.

## See also

[Security](../security.md) · [0008](0008-one-runner-per-run.md) · [0055](0055-where-a-conversation-works.md) · [0102](0102-first-start-without-a-tour.md) · [0108](0108-the-desktop-app.md)
