# 0088. Finding and deleting conversations

**Accepted** on 24 December 2026

## Context

[0061](0061-a-conversation.md) says what a person can do with old conversations: find them, remove the copy of one, or delete it for real. This settles how.

## Decision

**What the person decided is written down first.** "Delete" and "Remove the copy" are lines in `said.jsonl`, written only if nobody said anything since the person looked. From then on nothing more can be said there, and a removal that ends half way is finished at the next look. One that fails again is tried after a pause that grows, up to ten minutes, and not at every look. A restart of Flab tries it at once, and so does the person who asks for it again. The look that finishes removals leaves alone what a press is working on, and a press that finds somebody else at the folder waits for them, so that its answer says how it ended. The page shows that answer. After a minute the answer is that Flab goes on with it. Then the page follows it, for at most ten minutes, until it can say how it ended. For a copy, it looks at the conversation every two seconds, which says when the patch is safe, whether files are still going (`unfinished`), and what stayed. For a deletion, it asks again, because only that answer says whether the engine kept a copy. That nothing was decided counts only when two looks in a row say so, because Flab may still be looking at a large copy when the connection drops. If the last look gets no answer, the page says that it isn't known, and not what an earlier one said. An error of a deletion ends the following and is shown, so that no page goes around the growing pause. A question that isn't answered is given up: a look after ten seconds, a deletion after 90. The index hears when the last file of a copy goes, so tools that show the conversation hear it too.

**Saying yes names what was seen.** Without `sure`, the answer only says what would be lost. `sure` stands for the length of `said.jsonl`, the number of entries, the content of the copy or of the conversation's own folder, the commits and stashes in the copy, the branches, and the work items and runs made from it. If one of them changed, Flab asks again.

**The folder is moved away, then removed.** The runner asks the engine to delete its sessions and ends. Core takes the runner's lock, renames the folder to `.delete-<id>`, writes the journal, takes the words out of the databases, and removes the folder last. So a folder with that name means: not finished.

**Only what Flab's record says was decided is finished.** That is the line in `said.jsonl` or in the journal. A `.delete-<id>` folder is left alone while `<id>` exists, and gets another name if `<id>` is deleted.

**What can't be removed is said.** Such as a file of another account, which a container can leave. All that Flab wrote, which is all of the text, goes first. The rest goes as far as it can, and the list shows what stayed, where and why.

**Nothing is followed.** Removal opens the folder and works relative to it. A link is removed and never followed, a folder that was replaced with a link or another file system is refused, and so are names that go upwards. What Flab writes into the folder, it writes as a new file or in a new folder of its own, so never through a link.

**A runner whose folder is gone ends.** Every 10 seconds it looks whether the folder that it locked is still at its place. If twice in a row it surely isn't, it ends its engine and itself. A look that fails for another reason changes nothing.

**What is known of the engine is what was written down.** Before the engine is asked, that is recorded. If the runner dies before the answer is, Flab says that it doesn't know whether the engine kept a copy.

**The search has a database of its own,** `search.db`, made with FTS5 from titles, your messages and the answers, also of agents below. Commands, their output, thoughts and cards aren't in it. It is brought up to date when somebody searches, and made again if it is missing. A match is given back as pieces of text with a flag, not as markup.

**Deleted means also in the databases.** `flab.db`, `entries.db` and `search.db` overwrite what is deleted, the write-ahead logs are emptied, `flab.db` is rewritten, and the word index is built again.

**Removing the copy keeps a patch** of everything that differs from the commit that it was made from, in `removed-copy.diff`. The copy and its repository are moved away first, the patch is made from there and written to disk, and only then does anything go. A patch that is finished is never made again.

**No copy goes by itself,** neither with "Done" nor by its age. What is left over from many conversations goes with [one press in the group "Done"](0061-a-conversation.md#the-list-beside-the-conversation), which asks for each with its own `sure`. It is only for copies in which Flab finds nothing that would be lost and nothing for a patch. Flab doesn't know whether a change was taken over somewhere else, so a copy with one stays and is removed by itself, with the form that names what is in it.

**What the patch doesn't have is named before:** files that Git ignores, repositories inside of the copy, such as a submodule with work in it, stash entries, what is only staged, and commits that were made in the copy, of which only the one that Flab itself made is left out. Deleting names the commits and stashes also when the files of the copy are gone, and whatever else in the conversation's folder Flab didn't put there. Looking fetches nothing that a partial clone doesn't have. Flab runs no Git inside of an inner repository, so it says that it can't see what is changed there. Where it can't tell what is lost, it says that. A copy whose changes it can't read isn't removed on its own.

**Flab's own files aren't named among those.** A file with a fixed name, such as the record, is known by its name. The others are known only if what is in them is what Flab writes there, too: the note that the engine listed Flab's operations, by the key of the engine that runs; the cost that Claude Code counted, by the session; and the lines of the work item and of the tools that were shown. So a file of yours with a similar name, or with the same name and something else in it, is named. So is one of Flab's that nothing proves any more, such as the note that an engine left before Flab removed such notes. What is Flab's isn't in `sure` either: an idle engine removes its note by itself, and that mustn't turn down your yes.

**Everything in the private repository counts, whoever made it.** An engine can add working copies of its own to it, as Claude Code does with `EnterWorktree`. What isn't committed in one that is inside of the conversation's folder is named with its folder. A commit that no branch of your repository has is named with the branch of the private repository that has it. Where Flab can't tell, it says so. The conversation and "Leave as a branch" name those working copies, with the command that brings their commits into your repository. Their files are not in the patch and not in the branch that Flab makes.

**The command palette finds conversations too.** `Ctrl+K`, a word and Enter open one, also an old one that the list doesn't show. It asks the same search as the list of all conversations.

- **Commands come first, and nothing moves them.** The conversations stand below them, under a heading of their own, because their titles are words from outside and could look like a command. A command that a tool adds after that goes below the conversations, under a heading as well, so Enter and a press do what they did.
- **A conversation counts after half a second at its place,** like every button that has just appeared ([0057](0057-the-field-is-flabs.md)), and is pale until then, also the chosen one. Enter before that does nothing and isn't kept for later. A command counts at once, as before.
- **The line below the list says how far the search is,** and nothing in it can be pressed: that Flab still looks, how many it found, that it found none, or why it couldn't look. "None" is said only after an answer. What was found for other words goes with the first new letter.
- **Five are shown, the newest first.** If there are more, the last row leads to the list of all conversations with the same words in its search. "Find or delete conversations" is a command as well.
- **One that is found by its title opens where it is,** however often the words come later: the search always says that the title has them, beside the last three places. Otherwise its row quotes the newest place with the words and says who wrote it, and it opens at that place.
- **The words that were found are always in view,** in every script and also among very long words. Before them stands only as much as there is room for, which the page measures. A long title is shown in full, on as many lines as it needs. A title and a quote in Hebrew or Arabic run from right to left.
- **If Flab doesn't answer within 10 seconds, the palette says so.** What comes later is still shown.
- **One that makes a tool opens in Tools,** at the place with the words too.
- **Deleting stays in the list of all conversations.** A palette is for quick presses. One that was deleted while the palette was open says that it isn't there any more when you open it.
- **No tool learns what you type there or what is found.** The palette is Flab's own dialog, and the search is a request of Flab's page. The conversation that you open reaches tools as any other that you open does.

**All of this is in Flab's own part of the page.** A tool can't delete, and neither can an agent or a connector: the same rule as for sending a message. A program that has Flab's token can delete, as it can send messages.

## Alternatives

| Option | Why not |
| --- | --- |
| A search index in `entries.db` or `flab.db` | It can be thrown away alone, and a command that doesn't search never opens it |
| Index each entry when it is written | The runner would write a database that only searching needs |
| Read all files for each search | Too slow for 1,000 conversations |
| Delete in the folder where it is | Something that the engine left running could swap a folder for a link between the check and the removal |
| A trash folder that is emptied later | Delete has to mean it |
| Commands and conversations in the palette ordered together, by how well they fit | What comes later would move what you are about to press |
| The palette waits with the commands until the conversations are there | Every command would be slower, for something that is often not wanted |
| Enter opens the first conversation as soon as it is there | You would open one that you haven't seen |

## Consequences

- The first search after many changes is slower, because it brings the index up to date. See [experiment 42](../experiments/0042-searching-1000-conversations.md).
- A conversation that Flab can't read isn't in the search, and neither the palette nor the list says so yet.
- What a file system keeps of removed files, such as snapshots and backups, is not in Flab's hands. Neither is what an engine keeps elsewhere ([experiment 28](../experiments/0028-writing-while-agents-work.md)) or what a model's provider got.
- What a browser kept of a deleted conversation, such as a text that was never sent, goes when that browser shows the list or the conversation again.
- One that goes on elsewhere, on Forkline ([0084](0084-forkline-on-the-map.md)), isn't a conversation of Flab: it isn't in the list and the search doesn't find it, it can't be deleted and has no copy to remove, and a text to it stays in the browser until you send or empty it.
- The text that was made into a work item or a branch stays there.
