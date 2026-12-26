# 0003. Definitions live in Git and records in Flab, as files that only grow, and a journal is written before anything happens

**Accepted** on 23 December 2026

## Context

Flab handles two kinds of data. People write factories, products and layouts, and want to review and share them. Work produces runs, sessions and evidence, which are large, frequent and never edited.

Tools need to save two sorts of data too. Some of it is for everybody, such as a note about a run. Some is only for the tool itself, such as how its table is sorted. At first a tool could only do the second, and the browser kept it: another browser didn't see it, and clearing the browser lost it. Shared data has to survive the tool that made it ([0002](0002-small-core.md)).

A tool can also tell the others that something happened, and a person or a tool can ask for an action. Neither belongs to one thing that has a file: an event can be about a run, and an action about something that only exists elsewhere. Flab has to know afterwards what was asked for, also if it stopped in the middle ([0012](0012-record-before-acting.md)).

## Decision

### Definitions in Git, records in Flab

- **Definitions** (product, note, case, factory, workspace, extension) are YAML and Markdown in Git.
- **Records** (work item, session, run, evidence, experiment, decision) live in Flab's own storage, its data folder. There, files are the truth and SQLite is an index that can be made again ([0012](0012-record-before-acting.md), [0032](0032-work-items-in-files.md)).
- All definitions are in one Flab repository with `products/`, `factories/`, `workspaces/` and `tools/`. Product repositories need no Flab files. The folder of workspaces has its name from [0099](0099-a-workspace-is-a-file.md).
- What of a setting is shared, and what is only yours, is [the rule of 0101](0101-shared-and-yours.md#the-rule). What is only yours is never in the repository.
- A reference is `connection + kind + id`, plus a revision when the exact version matters.

The whole list is in the [shared model](../model.md#definitions).

### Shared things are files that only grow

A shared thing of a tool is a file with a line for each change, as for work items.

- **Each line has all of the data.** Flab doesn't know what the fields mean, so it can't say which of them belong together.
- **A change says which revision it is based on,** and is refused if there is a newer one, whatever changed. The tool gets `outdated`, reads again and decides.
- **Removing adds a line.** The file and its history stay.
- **An id can come from the tool,** for a thing that has a name elsewhere. Otherwise Flab makes one. No id can lead out of the folder.
- **Data is a JSON object of at most 256 KB.** Its fields keep their order, and numbers keep every digit.
- **What a tool writes doesn't have to be about something that Flab knows.** A reference can point to anything.

### A tool's own data is one file

What a tool keeps for itself is an object with a value for each key. It's replaced as a whole and has no history. A tool can only reach its own, up to 5 MB.

What a browser still has moves to the core by itself. The core takes it only if it has nothing for that key, and the page deletes its copy only after the core said that it has the same value.

### A journal, before anything happens

Events and actions go into a file for each month, which only grows.

**Actions**

- **The first line is on the device before anything is done.** If it can't be written, nothing happens.
- **The second line says how it ended:** `done`, `refused` (nothing happened), `failed` (it was tried) or `unknown`.
- **Without a second line, nobody knows.** Flab shows it as an action without a result, and never repeats it by itself.
- **An action goes on if the page is closed.** Whoever asked may never hear the result, but the journal does. A command from `flab.run` ends then ([0016](0016-named-commands.md)), because only its page wants to know. The command's own limits still count, and it ends with `flab serve`.
- **A command that Flab ended at a limit is `unknown`,** because it was in the middle of something.
- What is refused before it starts, such as an action that the tool didn't declare or a command that nobody allowed yet, leaves no line.

**What you change through a connection** has the same two lines, with your exact words, where they go and the key of the press ([0084](0084-forkline-on-the-map.md)). Each time that it is sent is a pair of its own. These aren't among the actions: a tool can be allowed to read those.

**Events**

- An event has a name, what it is about, and up to 16 KB of data. Larger things belong in a record.
- **They are delivered by reading.** Flab's stream only says that there is a new event. The page then asks for everything after the last one it had, and gives each tool those that it listens to. So nothing is lost while the connection is gone, and nothing comes twice.
- **A tool hears events from the moment it is opened.** For what came before, it asks.
- An event never starts anything by itself in this version.

The files, their lines and the index are in [Extending Flab](../extensions.md#where-it-is-kept).

## Alternatives

| Option | Why not |
| --- | --- |
| **Definitions and records** | |
| Flab files inside each product repository | It forces a team to accept Flab before one person can use it, and one factory couldn't serve many products. |
| Everything in a database | Definitions couldn't be reviewed, shared or rolled back with normal tools. |
| Records in Git too | Runs produce logs and diffs all day. Git isn't made for that. |
| **What tools save** | |
| Only in SQLite | Losing the index would lose data that exists nowhere else. |
| One file for each kind | One damaged file would hide everything of that kind. |
| Only the changed fields in each line, and a conflict only for the same field, as for work items | There, Flab knows the fields. Here, `start` and `end` could become a pair that nobody wrote. |
| The last one to write wins | It loses a change without telling anyone. |
| Merging changes automatically, with a CRDT | Every tool would need its library, and the result can still be wrong. |
| One file for each key of a tool's own data | Many tiny files for "sorted by cost". |
| Move everything out of the browser at once, when Flab starts | The page doesn't know which browsers have something. |
| JSON files in the Flab repository | They change all the time, and Git is for what people decide. |
| **The journal** | |
| Events only in memory, for tools that are open | A tool that was reloading would miss them, and nobody could look later. |
| Events with their data in Flab's stream | Two ways to deliver the same thing, and a slow page would hold on to all of it. |
| A file for each event or action | Thousands of tiny files, which every look at Flab compares. |
| One file for everything, for ever | It can't be put away in parts. |
| Write an action down when it has ended | After a crash, nobody would know that it was tried. |
| Actions in the file of the record | An action can be about something that has no file. |

## Consequences

- Promoting a factory changes one line in Git, and rolling back restores it.
- A path to a local repository is machine-specific, so it can't be written in a shared definition. It is only yours, in Flab's data folder.
- Removing a tool removes no data. The Tools workspace shows what there is, also of kinds that no tool describes.
- Changing one field of a shared thing writes all of them again. For something that changes every second, this is the wrong place.
- Every look at Flab compares all files, as with work items. [Experiment 19](../experiments/0019-tools-together.md) has the times.
- What a tool keeps for itself is the same in all your browsers. A tool that is open twice can find a value that the other one just wrote, and has to show it.
- Two pages that save different keys of one tool don't lose anything. For the same key, the last one wins.
- **Open:** there is no way yet to delete a file for good, or to clean up what a removed tool stored.
- A tool that publishes in a loop fills the disk slowly. The page stops it at 1,000 writes and events a minute, and shows that as an error of the tool.
- Files of past months can be moved away by hand while Flab isn't running. What was in them is then unknown to Flab.

## See also

[Shared model](../model.md) · [Extending Flab](../extensions.md#how-tools-work-together) · [0017](0017-tools-communicate-through-flab.md) · [0032](0032-work-items-in-files.md) · [0099](0099-a-workspace-is-a-file.md) · [0101](0101-shared-and-yours.md)
