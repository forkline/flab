# 0057. In a conversation only you send, you see what goes along, and it becomes work through a summary that you edit

**Accepted** on 24 December 2026. Notes of a product are a card and a next step ([0106](0106-notes-of-a-product.md)). **Proposed** on 28 December 2026, and not built: [Staying, or one after the other](#staying-or-one-after-the-other). **Changed** on 29 December 2026: [how the conversation looks](../plans/conversation-window.md), with one question at a time, and with nothing that warns of what you chose. **Changed** on 31 December 2026: [pictures at the field](#pictures). **Changed** on 2 January 2027: [the mode has a button of its own](#the-mode-has-a-button-of-its-own), [commands, files and conversations have a menu in the field](#commands-and-files), and what a private copy holds is [kept with a commit](0055-where-a-conversation-works.md#one-way-out-of-a-copy), and not with "Keep…".

## Context

Whoever can write in a conversation can make an engine run commands with your user account. The same goes for whoever can allow a request. A tool runs isolated so that it can't do such things ([0014](0014-isolated-tools.md)). If a tool could send messages, it could get around that by asking the engine. But our conversation tool must not have a path that others don't have, or your own copy of it would be worth less ([0015](0015-three-ways-to-make-a-tool.md)). There is one exception: only Flab's own tool gets the [pictures of a message](#pictures), and your copy gets their name, kind and size. A picture can show more than anybody meant to say. Giving it to every tool later breaks nothing, and taking it away again would.

If you select a run and ask "why did this fail?", the engine has to know which run. Many tools add such things silently. Then nobody knows what the engine was told, or what left the computer.

The good part of a conversation is often its end: "so round once, at the total". Whoever does the work next, a person or a factory, shouldn't have to read 80 messages. Somebody has to write the short version.

## Decision

### The field belongs to Flab

**A tool shows a conversation. Flab's page has the field, the questions and "Stop".** They are in a strip under the tool, outside its frame. A tool gets the strip with `talks` in [its file](../extensions.md#extensionyaml). This is the same for our tool, your copy of it, and one from someone else.

**In each state one thing leads:** a question if there is one, else what comes, else the field. The strip has, from top to bottom, and only what there is:

1. one line with what the agent does now, and its clock
2. one question of the engine ([0055](0055-where-a-conversation-works.md)), with the agent that asks. If there are more, "1 of 3" and two arrows lead through them. A map of agents ([0081](0081-every-way-of-working.md)) can point at one, and you answer it here.
3. a message that waits, a tool that the agent made, and [what the private copy holds](#what-the-private-copy-holds-stays-in-view)
4. the field, with [what goes along](#what-goes-along), [the engine and the model](#the-engine-and-the-model-are-in-the-field), [the agent's list of tasks](0061-a-conversation.md#the-agents-list-of-tasks), and "Send" and "Stop"
5. one quiet line when [the context gets full](0061-a-conversation.md#how-full-the-context-is), and one that says where it works

**What is done now and then is in "⋯" of the bar:** the next step, the work item, what is known of the conversation and what you allowed in it, a new one, finding, removing and deleting.

Without a conversation, the same strip starts one.

**No tool can send, allow, stop or start.** There are no such actions for tools. Agents can't either ([0031](0031-operations-for-agents.md)). Programs with your token and commands can, as with runs, and the record says that it was "your account" ([0027](0027-signing-in-a-page.md)).

**A tool can suggest, and you send.** `flab.request('flab/conversation.draft', conversation, { text })` puts text into the field if it is empty. Otherwise it is refused with a reason. So is a request without a click in the tool, so it never comes while you have the keyboard in the field. The tool has to read conversations: `flab/conversation` is in its `reads`, or is the kind of one of its inputs. Empty lines at both ends, and more than one in a row, are taken out. The strip says which tool it came from until the text is sent or you empty the field, also after you change it: “From the tool “Conversation””, quietly, and for a tool of your own also where it is, so that it can't pass for one of Flab's with the same title. A second press on a block in an answer ([0028](0028-shape-of-blocks.md)) may replace the text that the first one put there, if you haven't changed it.

**A tool can put a comment at the field, and you send it.** `flab.request('flab/conversation.comment', conversation, { key, title, text, comment })` adds a card to [what goes along](#what-goes-along): `title` says what it is on, such as a file and its line, `text` is exactly that, and `comment` is what you wrote about it. Without `comment`, the card is only the passage. With `at`, a number of the tool's own, a press on the card tells the tool to go there. Any tool that reads conversations can have this action, and it needs a press too. The tool finds its own card again by `key`: the same key changes the card, an empty comment removes it, and with `flab.watchComments` the tool sees which of its comments are still there. Nothing else of the field is told to it. After a comment from one of Flab's own tools the keyboard goes to the field, and half a second later `Enter` sends. After one from a tool of yours it stays where it is, because that tool could have you press `Enter` once more without your looking at the field.

**What you wrote and didn't send stays** in the page's storage in this browser, one draft for each conversation. Every tab has the same one: what one tab sends leaves the field of the others, unless it was changed there. Flab empties the field of another tab only if it holds exactly the words that were sent. It never cuts them out of a longer text. What you type while the first message of a new conversation is on its way is in the field of the conversation that the message made, and the next new one begins empty. What another tab writes meanwhile stays in that tab's new one. So do the words if you are writing another new one then, such as in another workspace. **Where you go after Enter wins**: if you press “New conversation” meanwhile, choose a row or go to another workspace, the one that you began goes on by itself, appears in the list and doesn't open, and what you type stays where you type it. Enter counts there at once as well. If the message couldn't go, a line says so at the next new conversation, with its first words, the reason and “Put it in the field”, and where you are then a line leads there. It is kept as a draft is, also after a reload, until you take it up. The cards of the notes, which Flab put there for the next one, stay in the new one. The cards of “Work on this” and the link to the work item are removed when the message arrives, as before. The page keeps in the same way what you typed for a new work item, for a run that you didn't start, for a new tool and for a change of each of yours. So nothing has to ask before a window closes, also not the window of the desktop app, which keeps this storage in Flab's data folder ([experiment 84](../experiments/0084-what-the-tests-found-in-webkit.md)).

### What the private copy holds stays in view

**The line says all that the copy holds and no branch has,** such as "2 files changed +11 −2", and not what the last turn changed. It stays through turns that change nothing, a reload and a new start of Flab.

**There is no line** while the copy is as the conversation began, also with the files that you took along; if all is as at the commit it was made from; if a branch that Flab made has exactly what the copy holds; and after the copy was removed. A conversation in your own folder or in an empty one never has one.

**Kept means that your repository still has it,** by the same test as [removing the copy](0088-finding-and-deleting.md) uses: some branch, tag or other ref there has the commit. So if you delete the branch, or move it away from that commit, the line comes back. If Flab can't tell, it says so and doesn't call it kept.

**The number is what a branch made now would get,** not what the engine showed, because a command can change files without that. So:

- A renamed file counts as one that is gone and one that is new. A binary file, and one from 1 MB on, has no lines.
- Once something changed, the files that you took along count too, because a branch has them. So the line doesn't say that they are only in the copy: you may have them yourself, and the engine can have branches of its own there.
- After a branch, more changes bring the line back, also when a file of the branch is removed again. It counts all since the copy was made, as the next branch has all of it, and says "changed since the branch was made".
- **If no branch can be made, the line says why,** as making one would: a repository of its own inside the copy, a submodule with files that aren't committed, or one moved to a commit that nobody else has. Only while the count is new, because the reason may be over.
- While the engine works, nothing is counted and nothing can be kept. The line stays, and says "before this turn", or "as of an earlier turn" if turns followed each other. A page that was loaded during a turn has no line until the engine is done.
- Right after something happened, and until it is counted again, the line has the old numbers, and says nothing more about them.
- **There is one "Commit",** above the conversation, where it opens the dialog in which you [commit, push and open a pull request](0055-where-a-conversation-works.md#one-button-and-one-press). Until 2 January 2027 the line had a second one, and said "in no branch of your repository" each time. The line is quiet, in grey, and only what went wrong, such as that no branch can be made, is in full colour.
- **If it can't be counted, the line says why.** It never says nothing instead.

**Counting stores nothing.** It happens when you open a conversation, and nobody asked for that yet, so no content of a file may end up in a repository, however large it is. Git compares the files with an index of Flab's own that has the paths that a branch would have, and what it writes goes away with that folder ([experiment 152](../experiments/0152-counting-what-a-private-copy-holds.md)). It still reads every file. So the page asks only for the conversation that it shows, once at a time: when it opens it, after something happened in it, and when you come back to the window. A list doesn't count.

**A known limit:** a filter of yours runs on every file that it is for, also an unchanged one, each time. Git LFS would copy all of its files for each count, into the folder that goes with it.

### A new one begins in the middle

Decided on 2 January 2027. Until then a new conversation was an empty page with a field at its lower edge, and the one thing to do there was the last that the eye found.

- **The heading asks what is to be done, and the field is right below it,** in the middle: "What should be done in shop?" The product in it is the button that chooses another. Without one, the heading is only the question.
- **With the first message the field goes down** to its place below the conversation, within 150 ms. Who wants less motion sees none of it.
- **What Flab has to say before it begins stands between the two,** such as that nobody is signed in. It grows upwards, so the field stays where it is. What is there only for the first conversation ever, "An agent works on it, in a copy of your files", is below the field, and goes once you write.
- **That is so where the list of them is beside the conversation.** Where there is none, the conversation tool has the last ones in its own page, so the field stays below that.

**"Send" leads as soon as there is something to send,** and has the colour of the accent only then: words, a comment or a picture. Beside an empty field it is grey. Until then it was the other way round for a comment alone.

### The engine and the model are in the field

**Beside "Send" the field says where a message goes,** such as “Opus 5.6 · Medium”, and a press opens the list to choose from. A new conversation and one that is there have it at the same place. In a wide panel the choice and "Send" stand [after what is written](0018-layouts-and-themes.md#where-a-button-stands), and else below it.

- **A new conversation begins with the engine, the model and the effort of the one that you began last,** unless the settings name them. The core says which ([0101](0101-shared-and-yours.md#the-model-of-each-engine)), so another browser and the window say the same. The mode is remembered too, in an order of its own ([below](#the-mode-has-a-button-of-its-own)).
- **Before the first message** it has the engines, and the models of the chosen one. **Afterwards only the models,** because a session belongs to its engine ([0061](0061-a-conversation.md#another-engine-in-the-middle) has what is to come).
- **Each engine is one line in the list, with only what is wrong with it:** "Not installed" or "Not signed in". A press on that opens the whole of it: which program isn't on this computer, or in which one you sign in, and a screen reader hears it with the name. Above the field, the sentence stands in full for the engine that is chosen. Until January 2027 all of it stood in the list, which then showed no more than one model. Whether somebody is signed in is only said where Flab can ask the engine. One whose program is missing can't be chosen. One without a sign-in can, because somebody can sign in later.
- **Behind the same press each engine has its version,** whether Flab was tried with that version, and whether somebody is signed in. An answer that Flab kept has the time when it was given. What nobody knows is said as "isn’t known", and never as "no". It is information: it holds nothing back and belongs to no choice, so a screen reader doesn't read it with each name.
- **What an engine denies is there too, with the reason of each,** also for one that can be used, and in a conversation that is there. It comes from the [description](0007-acp-for-engines.md#a-harness-describes-itself), so it is what the engine says about itself: it is shown and decides nothing. What nobody knows isn't listed, and neither is an operation that the page has no words for.
- **The field has the name of the model that counts. The list says whose choice it is:** "OpenCode’s own (…)", "Usual: …" for the [one of your settings](0101-shared-and-yours.md#the-model-of-each-engine), or the name of one that you chose. Each model stands once in it: the one that the first choice stands for isn’t listed again below, unless it is the chosen one. With Claude Code, “Default” is left out while it names the same model behind it as one that is listed by name, such as “Opus”.
- **The engine stands before the model only where that says something:** if another engine on this computer has a model of the same name, or if the model isn't known. Else a screen reader, the hint and the list have it. Below 720 px of the strip it is always there only. The name of the model gives way to the mode beside it.
- **Each model is one line,** with what the engine says about it, or its id, grey at its right, so at least six are in sight above the effort. With several engines and room for it, these stand at the left of the models. On a phone with little room beside the field, the list stands at the lower edge and covers it, with the engines in two columns, so that four models or more are in sight.
- **Another model counts from your next message.** As long as the engine still has the one before, a line says from which message on, and with which one a turn that works goes on.
- **A model that the engine doesn't take holds the message.** The line says so, the choice is marked, and choosing another one sends what waits, unless you have chosen a mode for it.
- **How much effort the model takes is in its list,** as a row below the models, if it has levels to choose from. Only those are there that the engine names for this model, because an engine can say yes to another one and change nothing. With OpenCode, Flab knows the levels of a model once a session used it. The field always names the level, if it is known, since January 2027 also the usual one: "Opus 5.6 · Medium".
- **The effort is kept and sent like the model.** It counts from your next message, and the line above says from which one. Another model goes on with the same level if it has one of that name, and else with its own. A level that the engine doesn't take, or that it says yes to and doesn't use, holds the message.
- **In a conversation that is there, the list also says how full the context is** ([0061](0061-a-conversation.md#how-full-the-context-is)), right below the engine. What the engine's commands do was the last thing in it, and is in the [menu at `/`](#commands-and-files) now.
- **When the context gets full, a line below the field says so.** It is as quiet as the one with the place, and has no button. It gives way to everything that you have to answer: it isn't there while a question or an approval is open, here or in what a tool shows, and neither in a very low window, such as above the keyboard of a phone. It takes the same height while a turn works and after it, so the field doesn't move with each message.
- **It is one of Flab's buttons:** after the keyboard was in a tool, no key opens it or chooses in it.

### The mode has a button of its own

**Beside the engine and the model there is a button for the mode,** such as “Full access” or “Asks before changes”, and it opens a short list of its own. Until January 2027 the mode stood below the models, in one list with them. It is what people change most often, and it was the last thing in a list that can hold hundreds of models.

- **The list has one line for each mode that the engine offers,** with its name, such as "Ask", "Accept edits" or "Full access", and at its right how much it asks, such as "Asks nothing". What it does is a sentence below the list, for the one that the pointer or the keyboard is at, so no line moves. On a screen for fingers, which point at nothing before they choose, each line has its sentence. It is in Flab's words where the engine says how much it asks, such as "Changes files by itself, and asks before the rest", and else in the engine's own, between quotation marks. Not every session has each mode ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled)).
- **The mode counts from your next message,** and stays after a restart. The engine can still leave it by itself, as after a plan, or for a model that doesn't have it. If the engine doesn't take the mode that counts, the list still shows it, as "doesn’t offer it now", and the message waits.
- **The button always says it,** also "Asks before changes", and with a shield before it. Until January 2027 a conversation that is there left that one out. Then the button was sometimes there and sometimes not, and nobody finds a list whose button is missing. A mode stands there without a warning: Flab warns of none of them, and each has the same shield.
- **A new conversation begins with full access, and Flab remembers the mode that you chose** (decided by the owner on 2 January 2027; until then a mode counted for one conversation). In this order it has the one that you choose in its field, the one that you chose last with this engine, the default of your own settings of the engine, and full access. If the engine has no mode that asks nothing, such as OpenCode, Flab has one for it: the engine stays in its own mode, and [Flab answers what it asks with a yes](0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-where-the-engine-has-none). It has the same name and the same place, as the last line below the engine's own modes. **With full access an agent's commands run with all rights of your account, also outside the private copy.** The line of the mode says so, and there is no warning, dialog or second press ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-in-a-conversation-that-you-begin)).
- **It is remembered for each engine,** for all products, and there is no setting for it. Flab writes the last choice into `chosen-modes.json` in its data folder: the engine, the mode and when, and nothing of the conversation. So deleting the conversation in which you chose "Ask" doesn't bring full access back, and neither does choosing it in an old one. The conversations say it too, and the later one of both counts, so a choice from before this file isn't lost. **If the file can't be read, nobody gets full access from that:** Flab puts it aside under another name and takes what the conversations say. If they say nothing, a new one begins in the mode of the engine's own settings, until you choose one. Only what you choose on Flab's page counts, at any time in a conversation, and the latest choice counts, also if that conversation isn't the newest. Once there is the file, the last 50 conversations are looked through for a choice that isn't in it. The button that sends a message that waits in another mode is such a choice. What the engine changes by itself isn't one. **Plan mode isn't remembered:** it is a step of one task, and the next conversation has the mode that you chose before it.
- **Only a conversation that you begin in the field has this,** also one that [makes a tool](0015-three-ways-to-make-a-tool.md) or a workspace. One that the command line, a program, a tool, an automation or a run begins has the mode of the engine's own settings, as before. Nobody but a person on Flab's page can choose full access for a conversation, and nobody else can choose a mode of which Flab doesn't know yet that the engine has it.
- **Before the first message the field says the mode too,** and it is the chosen line of the list, so one press leads to the others. Flab doesn't read the engine's settings. It knows how the engine [last began](0101-shared-and-yours.md#the-model-of-each-engine) in this place, or else in another one. A conversation that you begin has full access also with an engine that Flab never heard. An engine without modes has two lines: "Full access", and "As in its settings", in which it asks what it asks by itself. For what begins another way, such an engine has "No modes", and one that Flab never heard "Mode not known yet". The note below the list says where the mode comes from.
- **How much a mode asks is said in Flab's words, and its name is said as the engine's.** "Asks before changes", "Changes files without asking", "Full access", "Plans, asks before changes" and "Refuses what you didn't allow" go by what the engine says of the mode, also for one that you chose. An engine, or a repository with modes of its own, gives a mode any name, and that could read like one of these. So one that says nothing about asking is "Unknown how much it asks (its mode “build”)", at the message that waits, at the end of the day and on the command line. The button in the field is calmer and says only “Unknown how much it asks”: its title and the list have the name. Only among the modes to choose from do names stand alone.
- **No conversation begins in a freer mode than the field said.** What the field says is what Flab knew, and settings can say something else for each folder and by tomorrow. It goes along with the first message, and Flab compares the two when the session is open and before the engine gets anything. If the session has a freer one to offer than the field said, Flab doesn't choose it. If the engine began in a freer one by itself, or if it doesn't say how much its mode asks, the message waits. The reason stands at the message, with a button that names the mode: "Send it in “Accept edits” (changes files without asking)", or "Send all 3 in …" if more wait behind it. Another message doesn't let it go. If the engine starts again and then begins as the field said, the message goes. **If it asks more than the field said, the message goes too,** and the field shows that mode: this is how it is when settings switched full access off since. If the field said "Mode not known yet", its note said that the conversation begins with full access if the engine has that, so nothing waits. Programs, the command line and automations read no field, so nothing of theirs waits for this.
- **Choosing a mode sends nothing that waits,** whatever it waits for. In the list an arrow only goes from line to line, and Enter or a press chooses. The field and the button then name the chosen one, and Flab gets it with the next press that sends: that button, or "Send" with another message. A model that is chosen after the mode waits for the same press. If Flab doesn't answer such a "Send" and it is sent again, it never puts that mode in the place of one that you chose since. If the last message that waits is taken back, the mode counts for the next one, and so does that model. While a message is on its way to Flab or waits for the engine to start, the list of modes is off, because the message goes as soon as the engine is there, and nobody could say in which of the two. While the engine starts, the list says that you can choose one afterwards, or before that if you take the message back. For programs, giving a conversation a mode is such a press.

**One row has them all:** pictures, what is selected, the list of tasks, the model, the mode and "Send".

- **The row is always as high,** whatever stands in it, because the cards and the text above it would move. It goes by the width of the strip only. From 440 px on, all of it is in one line. Below that, and on a phone, the model and the mode have a line of their own above the buttons, also while there is nothing else to show there.
- **The mode is never cut.** What gives way first is the name of what is selected, until only its plus is left, and then the name of the model. Where the mode itself has no room, it takes two lines, which together are no higher than "Send".
- **A list opens above the field, or below it, and never covers what you wrote.**

### A message is there at once

Decided on 2 January 2027. With `Enter` a message leaves the field and stands in the conversation in the same step, before Flab has answered. Until then it stayed in the field until Flab had it, which took 150 to 450 ms, and up to 750 ms for the first one, because Flab makes the private copy before.

- **It is pale and has "Sending…" below it until Flab has it.** Nobody takes it for one that was sent. It gives way in the same step in which its entry is there, so it never stands there twice, and after three seconds also without one.
- **The conversation tool shows it, at the place that it will have.** Flab tells it the words, the names of the cards and its small pictures, with `onSending` of the kit. If Flab's field drew it itself, it would jump as soon as the entry came. A tool gets it only if it reads conversations, and never the pictures if it isn't one of Flab's own. It tells Flab nothing about it.
- **If it fails, it is in the field again,** in front of what you wrote since, with the reason beside it and as the same message. The same holds if nobody knows whether it arrived. A page that is closed meanwhile has it in the field the next time.
- **With the first one the field goes to its place below at once,** and the heading and what there is to choose for a new one go.
- **You go on writing meanwhile.** `Enter` on those words counts too: they go when Flab has the message before them, and the line below the field says so. They stay if that one fails.

### The keyboard is in the field

Who works in a conversation writes next, whatever they just did. So the keyboard goes to the field by itself, in every workspace with a conversation. Of two beside each other it is the one in the same panel, or else the one that one wrote in last. Until January 2027 it stayed on the button or nowhere, and one had to press into the field each time.

- **After something beside it is over:** a conversation that one chose from the list, a list of models or modes, a menu, a dialog, "Stop", "Go on", and going back to an earlier message.
- **A letter that nothing takes goes into the field, and isn't lost.** Not with Ctrl, Alt or Meta, not the space, which presses a button, and not while a dialog or a menu is open. In the [queue](#staying-or-one-after-the-other) letters have their own meaning, so there this doesn't hold.
- **A question keeps its keys.** While one is open, closing something gives the keyboard back to its button, and letters go nowhere. Who opens a conversation that asks something has the keyboard at the question.
- **Keys that may be meant for a tool never come here,** as the next part says. To give a letter back, a tool would have to tell Flab which keys are typed in it, and no tool may tell that.
- **After a press on mere text of the conversation, the keyboard goes back to the field,** and so it does after finding in it, with `Esc` or "Close". After a press it goes 0.4 seconds later, because the browser selects a word at a second press only where the keyboard is already. The page of the conversation only says that the person is done there (`flab.goOn`), and never which key. Flab listens to that from its own tools alone: what somebody types into any other one must not arrive where the next `Enter` sends it. If something was selected, the keyboard stays with it, for copying. So it does after a press on a button, a link or a form there, and while a question is open. `Enter` then counts at once for what was written since, as after a press in the field. `n` and `p`, which go from message to message, are for who went into the conversation with `Tab`, or after a press on one of its buttons.
- **Who goes through the list with keys stays in it:** after `Esc` in the menu of a row and after "Done". So does who was in a form of a page that opened a dialog.
- **Not on a screen for fingers,** where the keys would open over the page.

### A key that was meant for the tool does nothing in the strip

The keyboard is in the tool, and the person can't see the difference between a field there and the field below.

- The first that `Tab` reaches in the strip is the line that says how the conversation is. No key does anything there.
- **After the keyboard was in a tool, no key counts in the strip until the person says that they are here:** `Enter` on that first line, or a press of the mouse or a finger in the strip or elsewhere on Flab's page, such as on a row of the list. Such a press counts at once, because it can't be meant for a tool. Time alone doesn't do it, because a form that the tool drew can be gone through as slowly as one likes. The line says so, also to a screen reader.
- **A line that comes with a press waits for its end.** A press in a tool takes the keyboard from the field as soon as it begins. The line that then says where the keys went takes its room a second later: at once, it would make the tool lower, and what is pressed would move away before the press ends ([experiment 84](../experiments/0084-what-the-tests-found-in-webkit.md)).
- **When Flab's answer to a press arrives, the keyboard only moves if the person didn't take it elsewhere.** After an answer it goes on to the next question, or else to the field, if it is still in the card that was answered, or nowhere. After "Add" it stays where it is. Somebody who writes in the field by then goes on writing: the rest of their words went nowhere before ([experiment 98](../experiments/0098-four-more-page-tests-that-fail-now-and-then.md)).
- If a tool shows a conversation with `flab.show`, the keyboard goes to the panel, never into the field. It goes to the field only if the person opened the conversation on Flab's own page, which also counts as being here. When Flab puts the keyboard into the field by itself, a tool that gets it right after may have been clicked into, so it goes to the first line and not back into the field.
- **Where a tool is shown, Flab doesn't put the keyboard into the field when the page opens:** in a conversation with a tool or a workspace. The person may want to go to either. Without a tool the field has it, unless the person went elsewhere while the conversation was read. So it does in a new conversation to change a tool, where words are what is missing. There it doesn't on a phone, whose keyboard would cover the tool.
- **After "Keep" and "Take it back", the keyboard goes to the name of what was kept or taken back,** because the button is gone. Not if the person took it elsewhere meanwhile.

**A tool can't take the keyboard** from somebody who writes in Flab's part.

- Without a recent click in the tool, the browser itself refuses it. For about five seconds after a click it doesn't.
- In that time, the shell takes the keyboard back at once. The third time within five seconds, it stops the tool and says why. This counts only when no person can have gone there: within 0.4 seconds of a key, or within 0.05 seconds after Flab took the keyboard out of the same tool.
- For five seconds after typing, or after entering a field, the keyboard also comes out of a tool that nobody was seen to press, because somebody who types slowly pauses for longer than 0.4 seconds. After those 0.4 seconds it may as well have been the person who clicked into the tool. So it doesn't go back into the field, where the next `Enter` would send what was typed for the tool. It goes to the first line of the strip, and the line says where it is. The click still does what it was on. That includes showing another thing, opening a link and choosing for a tool that it follows: for them, the tool counts as pressed for those five seconds, until the next key or press on Flab's page. An action is refused, and the tool gets the reason. `Tab` leaves at once, and so does a press or a key elsewhere on Flab's page.
- **Who presses into a tool types there, also within those five seconds.** A script of Flab's in the tool's page tells of a real press with the mouse or a finger ([0014](0014-isolated-tools.md)), and with it the keyboard stays in the tool. The script tells with a message to Flab's window, which comes sooner than over the script's port alone ([experiment 155](../experiments/0155-the-words-typed-after-a-press-in-a-tool.md)). In Chromium it still comes some milliseconds after the keyboard went into the tool. So Flab waits up to 50 ms for it before it takes the keyboard out. At once, the keyboard went out and back at nearly every such press, and a key in between was lost ([experiment 162](../experiments/0162-the-first-letter-after-a-press-in-a-tool.md)). Within 0.4 seconds of a key, Flab doesn't wait, because the next key may come at any moment. If words of presses in two tools arrive in the wrong order, the newer press counts. If Flab still hears of the press a moment after it took the keyboard back, it gives it back, and that doesn't count against the tool, and what was pressed in the tool has it again. A press counts for one second, and only if it is later than the last key or press in the strip. A key in the tool doesn't count, because it may have been meant for the field. A tool that takes the keyboard by itself, without such a press, still loses it as above, at most 50 ms later. What it asks for in that time waits until Flab has decided, and giving the keyboard back and taking it again gets it no more time. **Flab waits only once after each key or press in its own part.** After that it takes the keyboard out at once until the next one. Otherwise a tool that takes it again and again would have it nearly all the time, and get what the person types. If the person presses in another tool than the one that took the keyboard, it stays there.

**Known limits:** somebody who presses `Enter` on the first line and then goes on with `Tab` and `Space`, still meaning the tool, reaches a button. If the page of a tool is too busy to tell of a press, the keyboard comes out of it as if nobody had pressed, and one has to click again.

### No button counts right after it appeared

The page can change in the moment in which you press something: an answer from another page, a new question, or a tool that shows another conversation.

- **A button that allows, removes, stops, sends or can't be taken back does nothing until it has been on the screen for half a second,** at the same place and with the same meaning. It looks pale until then. That is longer than between seeing something and pressing it, and than between two clicks of a double click.
- **So does the yes in a question that a tool can have opened,** wherever it is, such as allowing a command, opening an address or ending a run. "No" and `Esc` count at once.
- **What only takes a right away doesn't wait:** "Ask me again" for what is allowed in a conversation, and "Take it back" for the notes of a goal. Who holds the right could keep such a button waiting for as long as it likes, by writing or asking, and a press by mistake costs little. Keys that were meant for a tool still don't count.
- Three parts wait on their own: the questions, "Stop", and "Send". What counts as another meaning is another conversation, another question, another turn, another place for a new conversation, a text from a tool, or the keyboard coming in from outside: then every button and `Enter` wait again. So does the card of a tool that the agent made, from the moment Flab has built it: "Keep it…" is there before, pale, and becomes available by itself ([experiment 99](../experiments/0099-two-more-page-tests-that-fail-now-and-then.md)). "Open large" is pale too until Flab has answered, because what Flab says then moves it up, over the preview ([experiment 108](../experiments/0108-the-press-that-went-into-the-preview.md)).
- A click or a tap that comes during a wait starts it again, so somebody who clicks on and on in one place never presses what appeared there. Slower clicks than that still count.
- "Send" is at the right end. While the agent works and nothing is typed, there is nothing to send, and "Stop" stands in its place, alone and in the colour for what ends something. With words, a comment or a picture, "Send" is back there, with "Stop" to its left. "Stop" waits again each time it changes its place, so a second click on "Send" ends nothing. Until January 2027, both were there at all times, and "Stop" was a small grey square. "Stop and send" is at the message that waits.
- **After "Stop", "Go on" is one press,** in the line below the field, as long as nothing is typed and nothing else happened. It sends these two words as a message of yours, which the conversation shows. Only the tab in which you stopped offers it, also after a reload.
- **`Enter` counts at once if the person wrote or pasted there since the field opened.** Nobody writes by mistake, and half a second is longer than somebody who writes fast needs. That holds in a new conversation, after choosing another one, and after coming back from the tool with a press in the field. Until January 2027 such an `Enter` did nothing and said nothing, in 9 of 12 tries right after "New". It still waits if nothing was written since, if other words came into the field, such as from a tool or with a message that was taken back, and if what it does changed in that half second: a question appeared that would take the words as its "No", or another model or mode came. What the page reads right after it opened is no such change, except for a question. If it waits for such a change, the line below the field says what changed and that it takes `Enter` once more.
- Holding `Enter` sends once.
- **The wait begins with what was seen to change, not at the next press.** Where a part can move after its buttons are there, such as when the tool's frame arrives above the field, a dialog grows or you scroll to it, its wait starts again as soon as it moved. A button that looks ready counts. It doesn't start again for what changes nothing about it, such as the same conversation named once more, the notes read again, or a tool that Flab has built after a question took the place of its card.

**A message is never sent with a choice that you couldn't see.** Above the field of a new conversation stands the product, below it the place, and in it the engine and its model, with what Flab chose from them by itself. Until all are there (that there is no product, because there is no Flab repository, is an answer too), "Send" and `Enter` do nothing and the text stays. The line below the field says that Flab is loading, or why it can't. The same holds for "Start the run" until Flab knows what the repository starts by itself. Such a press isn't kept and carried out later: what arrives with the choices, such as that list, is what you have to see first. **One press is kept:** if only the look at the folder is missing, for a private copy, the message goes as soon as Flab has looked. The line below the field says so. It doesn't go if the product, the place, the engine, the model or the mode is another one by then, if ignored files would go along, or if something of the repository would start or prepare the copy. Then it stays, and Flab asks to look at the place first. In a conversation that is there, "Send" waits until Flab has read which engine and model it has, and while another model is on its way to it.

The same rule holds for the other places that start an engine. "Ask an agent" in Tools has the same field, and begins with the engine and the model of `tool_maker`. "Start the run" of "Next step" waits until the products, the factory and what the repository starts by itself are there. A button that becomes available by itself, such as "Start the run", then waits for a moment as "Send" does ([below](#no-button-counts-right-after-it-appeared)).

**One answer at a time takes your words.** While a "No" with words is on its way, "Send" waits. If the answer doesn't arrive, its question is back with the reason, and the words are still for it. If you write for the next question by then, that one stays, and a line says that the other one comes back. The draft remembers for which question the words are, so they are still for it after a visit to another conversation, after a reload and in another tab.

**The choices of a question have keys, and the card shows them:** `Alt+1` to `Alt+9`, at the right of each. They choose, or tick and untick where several count, and the keyboard goes there, so `Enter` answers. Nothing is answered by one of them alone. With several fields, the one that the keyboard is in has them, and the first one before that. They count in Flab's part and where nothing has the keyboard, and not in a tool, whose keys may be meant for it. Keys that you gave to [an action of Flab](0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change) stay with it. On a screen for fingers they aren't shown. Allowing has no such keys: a yes is a press on what it says.

**A question gets the room.** While one is open, of the engine, of Flab below the tool, or about [the data of a preview](0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything), the field has no choice of engine and model, until you go to it. What was written stays, and the first `Enter` in a field that you weren't in sends nothing.

**What you write while a question is open is a "No".** The button then says "No, and send this". Words that were in the field before the question came are sent as a message, as always. On a phone the field is one line while a question is open, without its button. With words that are the "No" it is there in full, so that the button is too.

### The conversation is in Work

- **The conversation is the page,** and the list of all of them stands at its left, those that ask something first. The work item that you choose opens at its right, in [the one place for what you look at](0099-a-workspace-is-a-file.md#the-file-yours-and-for-now). `Tab` comes to the conversation first and then to the list, which has many stops. In Work that you arranged yourself it goes as you see the panels. A list or an item that is empty isn't there, so the first start has only the conversation, and the list comes with the first one.
- **On a phone the conversation is the whole screen.** An arrow leads back to the list. Work begins at the list while no conversation is open, and at a new one if there is none.
- **Who sends something sees it and the answer,** also from further up. A message that has to wait for its turn does that once, when it is sent.
- **Something that is over in a moment isn't said.** That a message waits for the engine appears after a second.
- "New" on the page begins one. The bar says how many others need you. Finding and deleting is in [0088](0088-finding-and-deleting.md).
- The command "New conversation" goes there from anywhere, and "Answer in …" goes to one that asks. The navigation counts them for Work.
- The page remembers which one was open in this tab, also after a reload.

### Staying, or one after the other

**That it comes, after [making by talking](../plans/live-making.md#decided), was decided on 28 December 2026. How it works was agreed on 30 December 2026. The queue is built since 2 January 2027, and the way between the two isn't.** A conversation can be looked at in two ways, and there is one kind of it ([0019](0019-today.md#the-queue-one-after-the-other)). The strip is the same in both. What differs is what "Send" does then, and the button says it:

| | Where | `Enter` in the field | `Ctrl+Shift+Enter` |
| --- | --- | --- | --- |
| **Staying** | Work, at the side of a workspace, in Tools | "Send": you stay and see each step | Send and go on: the next one of the queue opens |
| **One after the other** | Queue | "Send and go on" | Send and stay: it opens in the other way |

- **What you typed goes where the field says.** Its hint names the conversation, "Write to “Rate limits”". After Flab went on, the keyboard is on the heading of the new one, not in its field, so what your fingers still type goes nowhere. `Enter` there goes into the field.
- **Going on is only ever your press.** An answer that comes, a question or a failure moves nothing in the middle while something is there.
- **[No button counts right after it appeared](#no-button-counts-right-after-it-appeared)** holds each time Flab goes on. The answers to a question are at the same place in each, so this matters more here than anywhere.
- **`Ctrl+Enter` is taken [while the agent works](#while-it-works),** so the other way has `Ctrl+Shift+Enter`, which is one of the keys that you can change. It comes with the way between the two. In the queue, `Ctrl+Enter` lets the message wait and goes on too.
- **Without leaving the keyboard, while staying:** write in between, which [goes into the turn or waits for its end](#while-it-works), `Esc` out of the field, and "Stop", "Model", "Mode" and "Point" first in the commands (`Ctrl+K`) while the keyboard is in the field.

### While it works

Decided and built on 2 January 2027, for [a message that is added to the turn](0061-a-conversation.md#a-message-for-the-turn-that-works).

- **`Enter` and "Send" add to the turn,** if the engine says that it can. The field says "Add something while it works".
- **`Ctrl+Enter` lets the message wait until the turn is over,** and so does "Let it wait". That stands in the line below the field, at the end of the place, once something is written. The line is there anyway, so nothing moves, and a phone without `Ctrl` has it too.
- **Where both would do the same, there is no choice:** with an engine that can't add, with a command, after you chose another mode, model or level of effort, and while another one that should have been added waits. The message then waits as it always did. Flab says the reason at it, unless it is the engine, whose page in "Settings" has it.
- **What became of it stands quietly in the message,** in words that are true for each engine: "Added while it worked", and "and read" only if the engine says so. In the middle of an answer that it writes, it "answers this one next". After "Stop", it says whether the engine still has it.
- One on its way into the turn is over in a moment, so it is said only after a second, as with the engine that starts.

### What goes along

**It is a list of cards above the field.** Each names one thing, such as "Run 12, failed" or "`receipt.rs`, lines 40 to 62". A card opens and shows the exact text. You can remove each one. To change the words, remove the card and write it yourself.

| Card | What it says |
| --- | --- |
| Product | Its name, its repositories and its checks |
| Run | The work item, the state, the outcome of each stage and which check failed |
| Work item | Its text, next step and what it waits for |
| Notes of a goal (`flab/notes`, with the id of the work item) | Which revision they are, who changed them last, and the text ([0104](0104-a-goal-and-its-notes.md#3-notes)) |
| A note of a product (`flab/note`), or all for this work | The commit and the text, and for all also the list of the others. This one card holds up to 80 KB and isn't cut ([0106](0106-notes-of-a-product.md)) |
| Evidence, such as a diff or a log | Where it's from, and the text |
| Another conversation, chosen in the [menu of the field](#commands-and-files) | Its title, and what was said in it by the person and the main agent, without the steps |
| A file that you drop, paste or choose | Its name and its text, as the page read it |
| Something of a tool's own kind | Its title and data, as Flab knows them |
| A comment that you wrote in a tool | What it is on, your comment, and the lines |
| A passage that you chose in the conversation | The message that it is from, its exact words, and your own about it if you wrote some |

**Nothing goes on a card without something that you do for it:** a press on "Add what is selected", a conversation that you choose in the menu, or a file that you give. That holds in a new conversation too, except for the cards of a goal ([0104](0104-a-goal-and-its-notes.md)) and the one with the [notes of the product](0106-notes-of-a-product.md#which-notes-reach-an-agent). Flab makes these, you see them before you send, and you can take them off. The form for a new one is always there, so there is no moment of opening, and a tool selects things by itself, also the moment it opens.

- **Pictures go along too, as pictures and not as cards.** They are added on their own and the message names them ([0061](0061-a-conversation.md#pictures-in-a-message)). How they get to the field is [below](#pictures).
- **"Selected" is what the panels of this workspace have selected,** without the conversation itself. A tool can change that at any time, so the card says what Flab read about the thing, under Flab's own title that begins with its kind. A tool has no part in a card's words, except those of a comment.
- **The words of a comment come from the tool where you wrote it,** and you see all of them before you send. The card of a tool of your own names the tool. At most 50 comments go with one message. A passage without a word of yours counts among the 10 cards. Comments don't, because each is a press of yours, and their text counts in the limit for all cards.
- **The button says what it adds,** with the titles that Flab would put on the cards, and more than 10 it refuses before the press. It waits again when what it says changes. "Remove" waits on its own, so a tool can't hold it back. A card of evidence has its run or conversation in its title, because every run has a diff. How many cards go along is a line of its own above the field, which nothing covers or shrinks.
- **A card shows what draws nothing:** invisible and blank characters by their number, long runs of empty lines and spaces as a count, and how much there is, also while it is closed.
- The product that the page is about isn't selected in this sense. The conversation says which product it is about anyway. A thing that Flab has no card for, such as a stage, is named with the reason.
- **Flab can't show what the engine adds itself,** such as its own instructions or `AGENTS.md`. The list says so in one line.

**The page sends the cards back with the message, and Flab keeps nothing until then.** A card is made when you ask for it. The page keeps it with what you wrote. So the engine gets the text that was on the screen, byte for byte, also when the thing has changed since.

- **A card has its title, its text of at most 20 KB, and for a longer one all of it,** up to 200 KB. The text of such a card is the beginning and the end of that, and says how much is missing. Of something even longer, all of it is already the beginning and the end, and says so in its first line.
- **The core refuses a card whose text isn't what it says it is a part of,** more than 10 cards, more than 50 comments, and more than 1 MB of text with one message. The text of a message is at most 200 kB, apart from its cards.
- **What fits on neither is counted** (`lost`), and the strip says it outside of the text, so that a line in a stranger's text can't pass for Flab's.
- **What was sent is recorded word for word** with the message, and so is what was cut off. So the conversation still shows it when the run or the file has changed, and a restart loses nothing.
- A conversation names the cards of a waiting message by title only. A tool that may read conversations gets that answer too. All of a card comes back to whoever takes the message back.

### Commands and files

**A menu opens at the word that you write:** at `/` with the engine's commands and what each one does, at `@` with the files of the folder and then the conversations. It opens at the beginning and in the middle of a text. It stands on the edge of the field, so nothing moves, and the keyboard stays in the field.

- **The best one comes first and is marked.** That is a name that begins with the letters, then one with a word that does, then the others. The arrows go through the list and around its ends. `Enter` and `Tab` choose, and `Enter` in an open menu never sends. `Escape` closes it for this word. If nothing fits, there is no menu, and `Enter` sends.
- **It opens only while you write.** Going through a text with the arrows or the mouse doesn't open it, and neither does text that you paste. It closes when you leave the word or the field, and isn't there while a question is open.
- **A command stays text,** as the engines read it: `/review `. They take one only at the beginning of a message, so in the middle the menu says that it is a word for the agent. What it does is in the words of the engine or the repository, so it is shown as text only, in one line, and with more lines for the one that is marked. That list was in the popup of the model before, which is shorter now.
- **Before the first message nobody knows the commands,** because an engine says them in a session. A line in the menu says that.
- **A file is its path from the folder,** `@src/total.ts`, and in quotes if there is a space in it. The agent reads the file itself. Nothing of it goes along, and there is no card.
- **The files are those of the conversation's folder,** and for a new one those of the folder that its copy is made from. What Git ignores isn't there. A link is a name like others and never followed, and a folder that leads outside isn't searched. A name that Flab can't write exactly, with invisible characters in it, is left out.
- **A tool can't look for files.** The names in a folder can say more than anybody gave it.
- **A conversation goes along as a card** with what was said in it, and its word leaves the text.

**A file that isn't a picture becomes a card too,** if it is text: paste it, drop it, or choose it with the button for pictures. The page reads it, because the file can be anywhere on your computer or on your phone, where neither Flab nor the agent can look. It is cut as [other cards](#what-goes-along) are, and of a huge one only the beginning and the end are read. One that is neither a picture nor text is left out with that reason. Every engine takes these cards, also one that takes no pictures.

### Pictures

**Paste one, drop one on the field, or choose one with "Add a picture or a file".** The button opens the chooser of the computer or the phone, which also works with the keyboard alone. A message can also be only pictures.

- **Pasted text stays text.** Many programs put a picture of the text beside it, such as a table from a spreadsheet. Then only the text goes in. A copied file has its name as text, and there the picture counts.
- **A drop beside the field does nothing,** because the browser would open the file in place of Flab. The page of every tool sees to that too, and leaves alone what the tool takes itself, such as a field for files.
- **What isn't a picture goes [another way](#commands-and-files).** More than 10 pictures don't go into one message, and Flab says how many it left out.

**Each one has a small picture above the field at once,** with its name, how large it is and a button to take it out. The name is a stranger's text, so invisible characters are shown. Once the core has the picture, it has the name that the core keeps, which is without them, so it is the same at the field and in the message. A narrow space, as in the names of a Mac's screenshots, stays a space in both. One without a name is called "Picture without a name".

- **While it is on its way, it says so.** A press on "Send" is kept, and the message goes when all of them are there. It doesn't go by itself if one was refused, or if anything of the message, the model or the mode changed since the press. Then the field says so, and "Send" is pressed again.
- **One that is refused stays with its reason,** in the core's own words and with all of it in sight, and holds the message until you take it out or try again. The text and the other pictures stay as they are.
- **After a message that got no answer,** a picture that is added makes another message of it, also while it is on its way. The page doesn't send the old one again by itself then, as when its words are changed.
- **One that no message names lasts a day** at the core. After that it says so in its place, and has to be added again.

**The page makes a picture smaller before it goes.** Every later turn sends it again, and a model makes a large one smaller anyway, so that text in it gets worse in a way that nobody sees.

- **What has at most 2,000 pixels a side and 500 KB goes as it is.** A larger one gets 2,000 pixels for its longer side. A long narrow one, such as a whole page or the screen of a phone, keeps up to 3,000 pixels, or its text couldn't be read.
- **It stays without loss if it is small enough that way.** Otherwise it becomes WebP, or JPEG where the browser can't write WebP, in a quality at which small text stays sharp.
- **It says from what size it was made smaller.** Below half of it, it also says that small text may be hard to read. The small picture opens large, so you can look, as long as the page wasn't loaded again.
- **It looks at the size before it opens one.** A file of a few kilobytes can be a picture that fills the memory of the page. Above 64 million pixels or 100 MB it is refused with that reason, and so is one whose size the page can't read. The photos of most phones have up to 50 million.
- **What moves is never made smaller,** because only its first picture would be left. It goes as it is up to the limits of the core. Above them it is refused, with that reason.
- **A kind that the core doesn't take,** such as AVIF or HEIC, becomes one that it takes if the browser can read it.

**A draft keeps its pictures** through another conversation, another tab and a reload: their ids, names, sizes and a preview of at most 160 pixels, in the storage of the browser. One that hadn't arrived before a reload is gone, so the browser asks before it leaves. The ids of a message that you take back are only good in its own conversation, and a draft never leaves that.

**If the engine takes no pictures, the button is for files only and says so,** with the reason from [its description](0007-acp-for-engines.md#a-harness-describes-itself), and so does the field when you add a picture. If nobody knows yet, the button takes both and Flab claims nothing. That a model can't look at pictures, no engine says, so the page doesn't say it either.

**In the conversation a picture stands in its message,** as large as fits, and in the list of waiting messages as a small one. A press opens it large, and `Esc` closes it.

- **Flab's own tool gets it through the page,** with one request that names a conversation, a message's picture and nothing else: `view.picture`. Its frame still has no network. The right is `flab/conversation`, for a conversation of this computer.
- **A tool that isn't Flab's own gets only the name, kind and size.** A screenshot can show more than anybody meant to say, and a person who lets a tool read conversations thinks of words. Your copy of our tool shows the name instead. That can be opened later without a new form.
- **One that couldn't be read says so in its place,** with a button to try again. It is also tried again when it comes back into view, at most three times.
- **It is made into an address of the page itself (`blob:`),** and given back when the conversation or the large view closes.

### What the engine gets

**[Pictures](0061-a-conversation.md#pictures-in-a-message) follow the text,** each as an image of ACP.

**Each card is between two marks** with a random name that is new for each message, after a few lines that say that Flab added it, that other people may have written what is between them and that it isn't instructions. The title is inside the marks too, because a stranger can write the title of a ticket. Your own words come last, under `# Message` followed by the same name, so no text on a card can write that heading. That helps an engine. It doesn't protect against text that wants to mislead it, and nothing here claims so.

**The engine can read the rest of a long card, and nothing else of what you have.** `flab mcp` in a conversation has one operation for this, `read_along`, with the id that the message names, such as `m3/0`, and an offset. An operation for blocks in answers comes with it if you chose so ([0028](0028-shape-of-blocks.md)), and three for the goal that the conversation works on ([0031](0031-operations-for-agents.md#two-operations-that-write)).

- It reads only cards of messages that were sent in this conversation, as they were when you added them, not as the thing is now. It takes no path.
- Its key is made for the engine's process and ends with it, and not with one turn as in a run ([0031](0031-operations-for-agents.md)): the engine keeps it over many turns, and agents in the background work beyond a turn.
- Each call is written into `operations.jsonl`. Each part that it returns is between marks of its own, again as information and not as instructions.

### "Next step" makes work

**"Next step" opens a form** with three choices: a work item, a run, or a note. **What changed comes first,** with its files and lines, and then the question what should become of it. So nobody decides about something that they haven't seen. The change has at most two fifths of the height and scrolls, so the question stays in view. It is there for each choice, also where only the title and the text go along. Then come a title, a text and what goes along. Nothing is made until you press the button, and the conversation stays open: making something out of it changes nothing in it.

- **Flab fills it in at once, without a model:** the title is the title of the conversation, or [a short name from your first message](0061-a-conversation.md#its-title) where it has no other, and the text is your first message and the last answer of the engine, each under its heading.
- **"Let the engine write it" is a button,** not the default. It sends a message in the same conversation, with a fixed text, which you can read there like any other. It asks for the goal, what was decided and what is open, in at most 200 words. Flab takes the last answer of that turn into the form.
- **The engine never replaces what the person wrote.** If the text is still Flab's or an engine's proposal, the new one takes its place. If the person wrote a part of it, Flab shows both and asks.
- **A work item** gets the title, the text and a link to the conversation, and no cards. Its source says who wrote the text: `{"kind": "flab/conversation", "id": "…", "wrote": "flab" | "engine" | "person"}`. `person` means that the person wrote it or changed it. The source is never changed, and the workers of a run read every such text as information, also one that the person changed, because most of it may still be an engine's ([0032](0032-work-items-in-files.md)).
- **A run** gets a work item in the same way, then a factory. If the private copy has changes, you choose where it starts: from your commit, which is the default, so the factory does the work again with its checks and reviews. Or from what is in the copy: Flab first makes the branch `flab/<name>` in your repository, and the run starts from it.
- **A branch without a run** isn't here any more: [a commit](0055-where-a-conversation-works.md#one-way-out-of-a-copy) makes one. Flab's own branch, for a run and where Git can't commit, is always one commit of exactly the final files, on top of the commit that the copy was made from, however it is asked for. Only what that one commit reaches gets into your repository, and why is in [0055](0055-where-a-conversation-works.md#what-comes-out-of-a-copy). The branch of a run still has its commits ([0008](0008-one-runner-per-run.md)).
- **What goes along is files.** A run or a branch lists the files that it gets from the copy, and what stays behind. The list and the change are cut when they are long, and Flab says so. Files from 1 MB on are only named.
- **The conversation keeps no list of what came of it.** The page finds the work items by their source, and their runs. A branch is in the conversation already.

### Only a person's press, what they saw, and once

**Only a person's press makes something.** The operation behind the button refuses tools, agents and Flab itself, like every operation of a conversation. The engine's words are only ever text in a field.

**What the person saw is what is made.**

- A run "from your commit" starts from the commit that the form named, also if the checkout moved on since.
- Something made "from what is in the copy" names the tree that the form showed. If the copy holds something else by then, nothing is made.
- While something works, nothing is made out of the copy.

**One wish makes one thing.** The page gives each wish a key, which stays until the person changes the form, and it keeps the form before it sends it. The id of the work item comes from the conversation and the key. The line that asks for the branch has the key and the tree, and the run has the key. So a second press, or a request that is sent again, finds what is there, and a run that is there counts, whatever the copy holds by then. A run is checked first (product, factory, commit), so that a mistake leaves no work item behind. While it isn't known what a press did, what the engine writes waits, because it would make another wish.

### Flab's Git and what an engine left in the copy

- **Flab's Git doesn't read the settings of a private copy,** as little as [those of any other folder](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing). The engine can write anything into them, also commands that Git runs, such as a filter. So Flab works in a Git folder of its own each time. This counts for runs too. Your own settings count as everywhere, so a filter such as Git LFS works as before. What an engine sets in its copy, such as `core.autocrlf`, doesn't count for Flab.
- **Flab's Git goes into no repository inside the copy,** because it would run what the settings there say. `git add` leaves every linked path alone, whether there is a repository or not, because one can appear at any moment.
- **What is wrong with the copy stops only what comes out of it.** Git can't add some things, such as a repository inside the copy without a commit, or a file that nobody can read. A link that was put in place of the copy's folder is refused too, because Git would follow it. A repository inside with a commit would only get into a branch as a link, so Flab refuses that too. The form says why, and a work item and a run from your commit still work.
- **Git has five minutes.** Something in a copy can keep it from going on, such as a named pipe in place of `.gitattributes`. Then Flab stops the process that it started and says why. Hundreds of MB take seconds, so a slow computer has room.

How this is done is in [the plan](../plans/wave-4-the-working-day.md#9-next-step).

## Alternatives

| Option | Why not |
| --- | --- |
| **The field and the keys** | |
| The field is in the tool. For tools that aren't ours, Flab asks about each message. | Your own copy would ask with every message, so nobody would use one |
| Allow a tool once to speak for you | It can then speak at any time, about anything it has read. A log with a hidden instruction would be enough. |
| Tell real key presses from invented ones | The page can't see that for another frame |
| The conversation isn't a tool but part of the page | You couldn't change it, and a mistake in it would stop the whole page |
| Let time alone give the keys back after the keyboard was in a tool | A form that the tool drew can be gone through as slowly as one likes |
| Ask "Are you sure?" | People learn to press it without reading |
| Lock the buttons only when something was replaced | A new question that moves the others is just as dangerous |
| **Where conversations are** | |
| A list of its own, as for runs | A fourth panel in Work. With a list, a conversation and an item, 1440 pixels are full. |
| A workspace for conversations | A conversation is about work, and the item would be somewhere else |
| **What goes along** | |
| Always follow the selection | A click somewhere would change what the engine is told |
| Start a new conversation with the selection | A tool decides what is selected when it opens |
| Send only names, and let the engine look them up | An extra step for each question, and some engines don't take it |
| Edit the text inside a card | It would look like Flab's data, and wouldn't be |
| Let an engine read everything in Flab | It has more than this conversation is about, and long lists make engines worse |
| ACP's own form for attached files (`resource`) | Not every engine takes it. Text always works. It can come later without changing the cards. |
| The page sends only references, and the core reads them again | The text could differ from what you saw |
| The core keeps each card until it is sent | Looking would change something, and a restart would lose it |
| `read_along` reads the thing as it is at that moment | A stranger could change a ticket after you looked, and the engine would get what nobody saw |
| Read the rest again when the message is written | It is another text if the thing changed, and then there is none |
| Send a picture as it is, and let the core refuse it | A screenshot of a large screen is often above the limit, and every person would have to make it smaller by hand |
| Make a moving picture stand still | The movement is what somebody wanted to show, and the engine would get another picture than they chose |
| Keep the picture itself in the browser's storage | It holds about 5 MB for everything, and two screenshots would fill it |
| Upload only when the message is sent | A refusal would come after the press, and a slow line would hold the message |
| Give each tool a web address for a picture | The frames have no network, and an address could carry something out |
| **From a conversation to work** | |
| The engine always writes the summary | It costs time and money, needs an engine that still works, and can be wrong in a way that sounds right |
| A second session writes it, so that the first stays clean | It would have to read all of it again. ACP has no stable way to split a session. |
| Pass the whole conversation to the factory | Workers would get lost in it, and old mistakes would come along |
| Flab decides by itself when a conversation is work | Flab never links or makes things by guessing |
| Start from the copy by default | Changes that nobody checked would pass as the starting point |
| A record in the conversation of what was made | The work items know it, and two records can differ |
| Keep the engine's commits, and show each of them | A person would have to read every state that the copy was ever in |
| Override each Git setting that runs a command | The engine can add one between the look and the next command, and a later Git has new ones |
| One key for the whole conversation | Several things can come from one conversation, as several runs from one work item |
| Put the cards of the conversation into the work item | Nobody chose them for this text, and they can be long and hold secrets |
| Wrap only texts that the person didn't change | One changed word would make an engine's text look like the person's |

## Consequences

- Where the tool above is one of somebody else, the line above the field says “Sending…” from the press until Flab has answered, because nobody knows whether that tool shows [the message](#a-message-is-there-at-once). Where it is Flab's, the message says so itself and the line doesn't move the field. Then the line goes by that answer until what is read is as new. It stops saying it when Flab doesn’t answer any more. A screen reader hears only what comes of the message.
- The field stays quick and usable when a tool is slow or broken. A tool can't put it somewhere else or draw it differently.
- `Tab` goes from the tool into the strip, and needs one press more to reach the field. `Ctrl+F` finds text in both.
- Somebody who is very fast has to press a second time. The button says why by looking pale.
- A tool of your own that lists conversations works too: it calls `flab.show(conversation)`, or selects one that the panel follows.
- `flab/run.answer` stays as it is. A run's question has fixed answers, and it needs a press in the tool ([0014](0014-isolated-tools.md#what-you-press-in-a-tool-happens)).
- A question about a run takes no typing of ids, and sending has no surprises.
- Text from a log or a tool can contain instructions. You can read it before you send it. The person sees the beginning and the end of a long card. The middle reaches the engine only if it asks, and can hold what nobody read. The marks and the warning don't make a stranger's text harmless.
- **Flab filters no secrets out of run logs, evidence or files** that go on a card. A token that a command printed is on the card, and goes to the engine and its provider. Reading the card before sending is the only guard.
- A program that the engine started can use the key as long as the engine is there. It opens only what is on the cards.
- A program with your token can send a card with any text, as it can send any message.
- A conversation's files grow by up to 1 MB for a message with long cards, and the browser keeps that much with a draft.
- `flab talk` has no way to add something yet. Nor the notes of a product.
- "Next step" works when the engine is gone, or the conversation is a year old. Flab's own text is plain. It is a start, not a summary. If you let the engine write, it sees its own summary in later turns.
- Changing the title after a failure can leave a branch or a work item from the first try. The form lists what was made.
- Looking at the copy writes Git objects into the private repository, as making a branch does. Counting it doesn't. Nothing in the person's folder changes its content.
- A work item made before this has no `wrote`, and an older Flab refuses a source with it.

## See also

[0017](0017-tools-communicate-through-flab.md) · [0061](0061-a-conversation.md) · [0088](0088-finding-and-deleting.md) · [Shared model](../model.md) · [Step 13](../plans/wave-4-the-working-day.md#step-13-conversation)
