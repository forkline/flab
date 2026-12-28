# Upgrading and removing Flab

## Upgrading

Run `npm install -g @forkline/flab` again, or replace the `flab` and `flab-app` programs that you built, and start it again. A window that is open stays the old one until you close it. If the new one has a newer database, it first copies the old one next to it, as `flab.db.from-version-N`, and keeps only that one copy. Deleting a conversation also deletes the copy, so that nothing of it stays behind.

The entry in your applications menu names one `flab`. If that one is gone, as after you removed an old version of Node, the next start of Flab puts itself there, and so does a newer one after an update with pnpm. While both are there otherwise, the entry stays as it is: run `flab desktop` with the one that it should start.

A Flab that is older than the database refuses to open it and changes nothing. Use the newer Flab. To go back instead, stop Flab, remove `flab.db-wal` and `flab.db-shm` if they are there, and put the copy in place of `flab.db`. With those two left, the newer database comes back. What happened since is read again from the files, and pages sign in again.

## Where everything is

| What | Where |
| --- | --- |
| The programs, `flab` and its window `flab-app` | npm's folder for global packages, or the files that you put there |
| The entry in your applications menu and its icon, if you added them | `applications/flab-app.desktop` and `icons/hicolor/scalable/apps/flab.svg`, in `$XDG_DATA_HOME` or else `~/.local/share` |
| Flab's data: work, notes, conversations, runs, their private copies, your settings, approvals and what tools keep | `$FLAB_DATA_DIR`, or else `$XDG_DATA_HOME/flab`, or else `~/.local/share/flab` |
| Your Flab repository: products, factories, tools, connections and workspaces | The folder that `flab_repository` in `settings.json` names |
| Which theme and where the navigation is, the key of a signed-in page | The storage of your browser for `localhost` and Flab's port. For Flab's own window, `app/webkit/` in its data folder |
| What Flab's own window prints, and its port and cache | `app/` in Flab's data folder. `app/log` is the newest start, `app/log.before` the one before, and `app/menu.log` what went wrong at the last start from the applications menu |
| Branches that Flab made for you from a conversation or a run | In your own repositories, named `flab/...` |
| What your engines keep of their sessions | In the engine's own folders, such as OpenCode's or Claude Code's |
| Git's name for you, if you gave it in "Setup" or "Settings" | Your Git configuration, usually `~/.gitconfig` |
| Token files that you made for connections | Where you wrote them |

## Removing

1. Stop Flab, by closing its windows, with Ctrl+C in its terminal or by stopping its service, and wait until no run works.
2. If you added Flab to your applications menu, take it out with `flab desktop --remove`, while `flab` is still there. Then delete the programs, with `npm uninstall -g @forkline/flab` if you installed them so, and Flab's data folder. **This deletes your work items, conversations and runs for good**, and the private copies with whatever was never made into a branch. Copy what you want to keep first.
3. The Flab repository is yours, and goes only if you delete it.

WebKitGTK is your system's, and other programs may use it. Flab leaves it there.
