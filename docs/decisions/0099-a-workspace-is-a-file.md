# 0099. A workspace is a file, and what you arrange stays yours until you save it there

**Accepted** on 25 December 2026; panel heights and tools that need room on 24 December · Of [step 18](../plans/wave-4-the-working-day.md#step-18-arranging), built (the file, Flab's own as files, panels inside of it, what stays for now, what is yours, comments in lists, arranging in words, with keys, by dragging and on a phone, saving it into the repository, and new ones in the page). · **Accepted** on 28 December 2026: [With an agent](#with-an-agent), built in the core and its API, not in the page. · Renames a folder of [0003](0003-definitions-and-records.md)

## Context

[0089](0089-dashboards-are-configured.md) wants a person to make a dashboard in a few minutes, in the page or with a short file. Until this, workspaces were written in the code of the page: a row of panels each, what you opened or closed was gone after a reload, and nothing could be moved.

What decides much of it:

- **A frame that moves in the page's tree loads again,** and Svelte moves lists that way. Moved by CSS, it stays as it is ([experiment 65](../experiments/0065-moving-a-frame.md)).
- **Flab kept your comments when it changed a field, but not in a list** ([0015](0015-three-ways-to-make-a-tool.md)). A layout is mostly lists.
- **A tool from your Flab repository opens without a question** ([0035](0035-one-file-for-a-tool.md)), and a command that you allowed is allowed for every value ([0016](0016-named-commands.md)). Before, only you opened a tool.
- **Panels share the height of the screen.** That suits a list with a viewer next to it. Today has seven small parts, most of one or two lines: at equal heights each would scroll on its own, and an empty one would take as much room as a full one.
- **A tool is in an isolated frame,** so the page around it can't see how high it is, or what it shows.

## Decision

### The file

A workspace is `workspaces/<name>.yaml` in the Flab repository: a title and a tree of **columns, each with panels from top to bottom**. A panel is a tool, a panel without code, `tabs`, or `columns` again, up to three deep. The format, its limits and what a mistake costs are in [Extending Flab](../extensions.md#workspaces).

- **A mistake costs only what it is about,** and `flab check` says the same as the page. There is no field for a version, as in all of Flab's files: fields are added, and never get another meaning.
- **The page always writes down what an input follows** when you arrange, so what you arranged doesn't change with the next panel.
- **What the file connects is never connected to something else by itself.** If you close what an input follows, it shows nothing and says why.
- **Tabs are panels in one place.** All of them are there, and only the front one is seen, so switching loads nothing. A tab says "asks" or "has a mistake" about a panel behind it. Selecting something brings the tab that shows it to the front, only after a press of the person.
- **This file never contains anything that runs on your computer.** A panel in it has no `commands`, and `from` is always a kind, because what you allow belongs to the folder of a tool.
- **One word.** The folder is `workspaces/`, "studio" goes away (and with it `kind: studio`), and the page says "workspace" everywhere. Two words for one thing was a mistake of the [earlier design](../research/earlier-design.md#contradictions-and-gaps), and nothing read `studios/` yet.

### Panels in the file

- A panel without code is read as the `extension.yaml` of a panel is, with `id`, `height` and inputs added, so the same text gives the same page. An input also says its `kind`, having no other place to say it, and the panel can then become a tool as it is.
- To the rest of Flab it is a tool called `local/<workspace>.<id>`. It is in no list of tools, so you can't open it elsewhere, copy it or ask for a change. What it keeps stays under that name.
- It is built when its own part of the file changes, or Flab. Moving it, or changing its height or what it follows, builds nothing.

**A workspace can be joined** (`joined: true`): its panels reach the edges, with a line between them in place of a frame each, and no row with the title stands above them. It is for a workspace that one works in all day, as Flab's own Work and Queue are: in Work, two rows of buttons above the conversation took 100 pixels, and said the name of the place that the bar says already. Nothing that the row had is lost: it is under "This workspace" in the menu of each panel, at the end of the "…" of a conversation, and in the commands. What makes something new, such as "New", stands in the head of the list. The title stays the heading of the page for a screen reader. While one arranges, on a phone and in a workspace with nothing open, the row is there as before. It is an attribute of the file and not of Work, so yours can have it too. It can't go with `flows`, where panels are as high as what they show.

### Flab's own workspaces

- **Today, Work, Runs and Factories are such files,** in `crates/flab-core/src/workspaces`. The page reads them when it is built, so it shows them before Flab has answered. Nothing else in the page knows their panels, except where Flab shows a thing by itself: in the workspace that you look at, if something there selects it and a panel shows what is selected, otherwise in Flab's own one for that kind. Their icons and the line below the title are in the page.
- **Their panels are free,** as before: what you close isn't remembered as something that the file says, and what followed it goes on showing the same. If you open the same tool again, it has that selected, and what followed it follows it again. What you pinned yourself stays. A tool with commands doesn't wait there, as these files are Flab's.
- **A panel can stay out while there is nothing to show,** `when_empty: hidden`: the automations in Runs, and in Work the conversations, the product notes, the work items and the one that you choose. Only those five tools can, as the page has to know how to tell. It doesn't come or go under a pointer or the keyboard. One that you closed stays closed, and one that you opened yourself isn't opened twice.
- **Tools stays a page of Flab.** It isn't made of panels, and it's where you repair the others.
- **What you arrange in one of them is yours, whole.** An update of Flab doesn't touch it and is never mixed in. If Flab's own one is different now, the button about it says so, with "Show the difference" and "Back to Flab's", which can be undone.
- **A file in your repository with one of these names,** such as `workspaces/today.yaml`, takes the place of Flab's only after you said so on this computer, with "Use the file" in that workspace (saving from the page says it too). Otherwise a `git pull` could give you another Work ([0015](0015-three-ways-to-make-a-tool.md)). The yes is for the name, on this computer: later changes of the file count, as those of any workspace. "Show Flab's own" takes it back. Only Flab's page can say either. A file that is off counts as not used.

### The file, yours, and for now

| | Where it is | When it is written |
| --- | --- | --- |
| **The file** | `workspaces/<name>.yaml` in the Flab repository | By you, your editor or an agent there. By Flab only with "Save to the file", and from its history. |
| **Yours** | `workspaces/<name>.json` in Flab's data folder, with the arrangement, a turn that goes up with every change, what it began from and the one before | With "Keep", and with every step while you arrange. All your browsers have it. |
| **For now** | In this tab, as a list of what you changed | When you open, close, pin or follow something without arranging. A reload keeps it. |

**Built:** all three. If the file changes, every page shows the new one at once, and tools that stay are not loaded again. A file that disappears while you look at it stays as it was, with a line, until you reload. A panel that you open has a column of its own on the right and stays when the file changes; one that you closed comes back when the file says something else.

**What you open from a list comes where the detail is,** not in a new column: a note in Work, or anything else that is chosen and has no panel yet. The detail is the last panel that follows another one and isn't a conversation. The new one is a tab there, the detail stays loaded behind it, and the list stays in sight. The next one takes the same tab, unless you pinned or changed it. Selecting something in the list brings the detail to the front again. On a page that flows, and with "Open" from the commands, it gets a place of its own.

**In Flab's own Work there is one place for all of it,** at the right of the conversation, whether it comes from a list, a conversation or the commands. More than one are tabs there. So the conversation never gets narrower with the second thing that you open, and it's always clear where to look. Only one of its own lists goes to its place at the left, also if you had closed it or it was out because it is empty: in one place with the detail, a press in the list would show nothing. The same holds on a phone: its tab has the place that Work gives it there, such as "Conversations" before "Work items" and "Work item". With one of its lists and something at the right, "Keep" writes 20, 40 and 40 of 100 as widths. In a wide window that is what you saw. Below 1200 pixels you saw two of the three columns, and what is kept has all three, because it also holds in a wider one. Work that you arranged yourself, and a file of that name, go by the rule above as before.

**Below 1200 pixels the lists of Flab's own Work give way** while something is at the right, because three columns would leave the conversation about 300. Closing it brings them back, and so do going to a list by its name and "1 more needs you" in the conversation. A list that you brought back stays while you choose one after another in it, so that each one that waits takes one press. It gives way again when you open or choose something at the right. The lists stay loaded meanwhile. The keyboard goes from the list to what came. What comes to the right without you, such as the first work item, which its list selects, takes no list away: until you open it, it is what gives way. While you arrange, all panels are there.

**Closing something at the right leads to what you see:** the tab that is in front then, otherwise the list that it was chosen from, otherwise the conversation. A note that you close leaves Work as it was before, also when the work item behind it came without you.

**Opening what is open goes to it,** as what you opened now stays: with "Open" from the commands or in Tools, and for a thing that a panel of that tool already shows. It comes to the front and gets the keyboard. A second panel of a tool is made only if you ask for it, with "Another …" in the commands, which is there while one is open.

**For now:**

- **It is what you changed, not a layout:** what you closed, what you opened, and what you pinned or chose to follow. So a new file changes below it. What is about a panel that is gone is left out.
- **The title says it:** "Changed for now", with "Keep" and "Put back", beside it, so that no panel moves down. In a joined workspace both are in the menus, as "Keep what is open here" and "Put back what was here". What Flab opened by itself, such as a map or a note, stays across a reload too, and doesn't count.
- **"Keep" writes what you see as yours.** Each input says what it follows, or that it shows nothing, so that it doesn't change with the next panel. Which conversation is talked in isn't part of it. A panel that stays out while empty keeps its place. What stays isn't loaded again.

A note that you keep from what a panel shows, with "Keep as a note" or "Keep as a decision", isn't opened over that panel: you are likely still busy there. A line says that it is committed, with "Open it". "Keep in the product" says so in its form. "New note" opens what it made.

**Yours:**

- **Yours counts before the file,** and is a whole arrangement, not a list of differences. Merging layouts gave results that nobody wanted ([earlier design](../research/earlier-design.md#clean-merges-that-nobody-wanted)). It says which panels there are, their places, sizes and what follows what. The title and the note stay those of the file, and so does what a panel without code is: yours names it by its id, as it names a tool.
- **It is kept as data, not as YAML,** so that nothing has to write a file to keep it.
- **One small button says it,** "Arranged by you", beside "Arrange". In a joined workspace the same sentence and the same entries are in the menus. It opens "Arranged only on this computer" with "Show the difference", "Save to the file" and "Use the file" or "Back to Flab's". The last one puts yours away, and a line with "Bring it back" undoes it. That line is there until the next thing that you do, and then the menu and the commands have "Bring back how you arranged it". This was a line of its own above the panels until 31 December 2026, and cost them its height on every visit for something that is said once.
- **A tool with commands waits in yours as in a file,** unless you had opened it in what you kept. The yes is for the whole wiring of yours, so a change of the file doesn't ask again.
- **Nothing of it is lost by itself.** What a newer Flab wrote and this one can't read stays as it is, with a line that says so. A file that isn't JSON is put aside, as `<name>.json.unreadable`, before anything is written there. Files with an arrangement are never removed to make room. With `--safe`, yours isn't read and Flab refuses every change of a workspace, so the page offers none and says why.
- **Only Flab's page changes yours.** A tool, an agent and a program with Flab's token get no.

### Into the repository

- **"Save to the file" is one commit of that one file,** with the plan, the difference and the rules of [0015](0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first): your name, never a push, and everything else that is changed or staged stays. It is behind the button about your arrangement and in the commands. Without a Git repository everything works but this.
- **Unlike for a tool, there is never a second commit first.** A file with changes that nobody committed is refused, with how to commit or drop them. Saving would mix them with yours, in a commit that you didn't read as two.
- **What goes in is what others have.** A pin stays only to a product, a note of one, a factory, the address of a repository, or a thing of a connection that the repository has, and one that the file had already. A pin to a run, a work item or a conversation stays out, and so does a path of this computer. The plan names each one. What the file said for that input stays.
- **The file stays yours to write.** Flab changes its text where the arrangement says something else, so comments, order and unknown fields stay, and the plan names the comments that would go. A panel without code keeps what the file says it is.
- **If the file changed since you began,** the plan shows both, column by column, above the difference. Saving puts yours in its place: the other one is in the history, and yours can be brought back. If it changes while you look at the plan, nothing happens and you get the new one.
- **Then nothing is arranged only here.** The arrangement is kept as the one before, so "Bring it back" has it, with its pins. What you had opened with commands is open in the file too, unless something stayed out. For one of Flab's own, the file counts here at once. For others, after "Use the file".
- **"History of the file",** in the commands, goes back to an earlier one or removes the file. Each is a new commit, with a plan.

- **Settings are apart from this.** A value of yours, such as which account or which filter, doesn't make the workspace your own copy ([0101](0101-shared-and-yours.md)). "Save to the file" gives each a tick, "in the file too", which isn't set ([part 6 of step 22](../plans/wave-4-the-working-day.md#part-6-configured-dashboards)).
- **A pin to a run, a work item or a conversation stays out of the file,** because others don't have it. The plan names each one.
- **If the file changes while you have your own, or are arranging,** yours goes on. The button about your arrangement says so then, in the colour for what wants attention, "The file changed", or for Flab's own "Flab's own one is different now", with "Show the difference", which lists both column by column, and "Use the file" or "Back to Flab's".
- **Two tabs:** every change names the turn that it saw. If another tab was faster, this one shows that arrangement and says so.

### Leaving the page while something is on its way

A page that goes away takes along what it hasn't sent and can cut off what it has. So while a change of a workspace is on its way (a step of arranging, "Keep", settings of a panel, the order and what is hidden, a new or removed one), a reload, closing the tab or going to another site gets the browser's question. In the usual case that is a few milliseconds, and nobody sees it.

**A step of arranging that Flab doesn't take because it doesn't answer stays in the tab,** with a line that says so, and the page goes on asking before it is left. It is sent again when Flab answers again, with the next step, or with "Done". If Flab has it already and only the answer got lost, Flab takes it as it is. It is given up only when Flab says that another tab was first, or that it is more than a workspace keeps.

Not chosen: `keepalive` on the request, which has a limit of size and keeps only the request that has started, and not those that wait for it; and keeping unsent steps in the browser to send after a reload, which needs its own rules for two tabs.

### Arranging

"Arrange", in the heading, in the menus of a joined workspace and in the commands, begins with what you see, so what is there for now is kept. While you arrange, a cover is over each panel: the tools go on, and get no click and no key. **Built,** in all three ways and for a phone ([parts 7 to 9](../plans/wave-4-the-working-day.md#7-arranging-in-words-and-with-keys)).

- **Six operations, and every way of asking uses the same ones:** put a panel at a side of another or as its tab, swap two, resize, add, change what is in a place, remove. All of them are there in words, under "Place". Keys and dragging are only quicker. The gestures are in [Design](../design/README.md#arranging-a-workspace).
- **Every step is kept as yours,** so there is no button to keep it. Steps go to Flab one after the other, and [leaving the page asks first](#leaving-the-page-while-something-is-on-its-way) while one is on its way, so a reload doesn't lose one. Opening the mode alone changes nothing.
- **Beside a panel** means a column beside it if it is alone in its column, and otherwise two columns in its place. Where a file couldn't say that, three deep, or on a page that flows, it is a column of its own.
- **A size is a share out of 100,** moved in steps of 5, and nothing gets less than 10. Columns that didn't say a width start from what they have on the screen. On a page that flows, a panel is as high as what it shows, and only widths change.
- **Removing a panel that others follow asks first,** and says who. They then show nothing, until you choose what they follow: what was connected is never connected to something else by itself.
- **Undo** brings back a layout, and never something that you took back, such as an allowed command: what you said yes to is apart from the steps. It goes back 50 steps.
- **`Escape` puts back what was,** and ends arranging. "Put back" does the same and stays, and is also offered after "Done", as long as nothing else changed yours since. Both are a step like any other.
- **Nothing moves by itself.** While you arrange, a changed file waits below, a panel that stays out while empty doesn't come, and for half a second after something moved, a press of the pointer on a cover does nothing ([0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)).
- **What moved where is said,** such as "Run is now in column 1 of 2, below Runs", for the eye and for a screen reader.
- **`Tab` goes as one sees** in what you arranged. The order on a phone, `phone`, stays as it is.
- **Panels never change their place in the tree of the page.** A workspace is one grid: its columns are the grid's columns, every edge of a panel is a line, and CSS gives each panel its lines and its turn for `Tab`. So moving loads no frame again. A panel that you remove is closed: one that undo brings back starts anew.
- **Nothing moves before the pointer is let go,** also when a line between two panels is dragged. `Escape` then only stops the drag. Near an edge, what can scroll does.
- **The lines are there only while you arrange, and only if you ask,** with "Connections". Each goes from the panel that selects to the one that follows, with an arrow, and says in words who follows whom and what kind of thing it is, so that nothing is said by colour alone.
- **On a phone, arranging is a list,** with up, down and `⋯` for each panel. Up and down change only the order there, `phone`. Adding, removing, what is in a place and what it follows count on every screen, and the list says so. Where a phone shows one panel at a time, "Arrange" is at the end of the row of their names, so that it takes no height from what a panel shows, such as a question of the engine.
- **A tool that you open while arranging is a step of it,** such as "Another Runs" from the commands: it is kept, and undo takes it out. What is open already is gone to, and said.
- **"Save to the file" and the history of the file end arranging,** because what they do is no step of it: undo starts anew after them, and "Put back" isn't offered for what was saved.
- **"Add a panel" adds a tool that there is, or [makes a new panel](#new-ones).** Going to the form ends arranging, so undo starts anew after it, as after saving.

### With an agent

**Accepted on 28 December 2026.** The core and its API are built, and of the page the way from a tool to a workspace. Not built yet are "Change with an agent" at the side of any workspace, "Back to before" at a step in the conversation, "Show mine", and that a step waits while you drag or type. [The plan](../plans/live-making.md#4-one-conversation-for-a-tool-or-a-whole-workspace) has the steps, and [two prototypes](../design/README.md#making-by-talking) show it. Since 29 December 2026 it is one feature with ["Ask an agent" in Tools](0015-three-ways-to-make-a-tool.md#making-by-talking-live).

**One conversation is enough for a workspace,** with its tools. "Change with an agent" is next to "Arrange", in the commands and in `⋯` of each panel, in every workspace, and a conversation from "Ask an agent" can end as a workspace too, when you say "put the runs beside it". What the agent changes shows up in the workspace itself, as it happens.

**The conversation is part of the page and not a panel.** So it is in no arrangement, moves nothing when it is closed, and can't be taken out by the agent. It works in ["Only Flab"](0055-where-a-conversation-works.md#only-flab) and knows which workspace it is about. You say which one by opening it there. A conversation that is about none yet can get one from the agent: a new, empty one, or one that you named, such as "put it into my Work workspace". Nothing is written by that, and you see which one it is before you keep. After that, only you can change it.

**The agent changes a draft, and only you change yours.** That keeps "a tool can't read or change a workspace" and "only Flab's page changes yours":

- **`show_workspace` takes the whole workspace,** written as its [file](#the-file), and names the turn that the agent saw. Flab checks it as it checks a file, and says what is wrong in words that a model can repair. Flab works out what is different from the version before, panel by panel, and one call is one step. Six operations, one for each kind of change, were the plan before: the agent would have to learn them, and a new workspace would take a dozen calls. A call with an old turn is refused, with what changed since.
- **A panel keeps its id** as long as it stays, so that the page doesn't load it again.
- **The draft is in the folder of the conversation,** with its versions. The page shows it on top of what you have. Nothing of yours is written before "Keep".
- **`read_workspace` gives how the workspace is made** as it is now, with what you arranged, and the tools that can be in it with what they select and follow. Not what they show. Titles are a stranger's words, and are between marks.
- **The file's own words stay.** For a workspace that has a file, or is Flab's own, the title, the note, the icon, `flows` and `joined` can't be changed in a draft, because what you keep of it is an arrangement.
- **"This panel" is what you point at.** "Point" in the field, or `⋯` of the panel, puts it on a card that you see and can remove. Flab never adds what you happened to look at.

**It moves so that the eye can follow:** the others glide, the new place comes up in the gap, and its step in the conversation lights up at the same moment ([what moves](../plans/live-making.md#what-moves)). Nothing scrolls by itself.

**You see what just changed, and what isn't kept:**

- **A panel that a step changed has a soft ring for a moment,** also for those who want less motion. On a phone, the button with its name says that it has something new.
- **In a workspace that you had, "New" and "Changed" stand at the panel's title.** In a new workspace all of it is new, so nothing says so. An earlier prototype had a dashed outline around each new panel. With three of them it was the loudest thing on the screen, and said nothing.
- **"Not kept yet", with "Undo", "Redo" and "Keep", is below the workspace.** It has no number of changes: nobody needs it, and panels and steps give different ones. The bar is the same for a single tool and at the same place, so "Keep" doesn't move when a tool becomes a workspace.
- **A line above the bar names the tools** that "Keep" adds to yours or changes there. One of yours has the title there that you know, also if the agent gave it another one. The line also names each tool that will ask for its commands: "“Pods of the shop” runs commands, and asks you at its first one". A panel says "Changed" also when only its tool is another one.
- "Show mine" on a changed panel shows yours in its place while you want it.

**Nothing of yours is lost, or loaded again.** A panel that the agent moves is moved by CSS, as in arranging. One that it takes out or changes stays loaded behind until you keep the draft. One that has something you typed says so before it goes.

**One line of steps, for both of you.** While there is a draft, what you arrange is a step of it too, with your name on it.

- **"Undo" takes back the last one,** whoever made it, as `Ctrl+Z` does. It doesn't go back beyond the last "Keep". "Redo" brings back what "Undo" took, until there is another step.
- **A new version of a tool in it is a step as well,** also when nothing else changed. Each step knows the version of every tool, and "Undo", "Redo" and going back bring the tools with it. A version that comes back has a new number, and the agent goes on from its files. That "Undo" took back a tool with the whole workspace, and kept the newer version of it, was a mistake.
- **Back at what was kept, it says "Kept",** and "Redo" is still there.
- **What an agent shows of a tool doesn't make its own turn old,** so it can show a tool and then the workspace with it. A step of yours does.
- **Each step in the conversation has "Back to before"**, and says which others go with it. Each step says where in the conversation it happened, and what it did to which panel.
- The agent hears at its next call what you took back, and is told not to do it again.
- Steps stay after a reload, the last 50, and also after the agent has ended.

**"Keep" is for all of it,** in one press and without a further question: the arrangement becomes yours, or it becomes a new workspace, and the tools that the conversation made and that are in it go into the Flab repository. All of it or nothing, and a press that is sent twice does it once.

- **It keeps what you saw.** The page sends the revision of each tool that it shows, as with a single tool. If there is another one by then, nothing is kept, the page says why and shows the newer one. Until each tool is there in its newest version, "Keep" waits and says so.
- **The tools are one commit together,** not [one each](0015-three-ways-to-make-a-tool.md#keep-with-one-press), so that a failure can't leave half of them.
- **If Flab ends in the middle,** nothing says that it is kept, and the next press does all of it, under the same name. What was written before is noted in the draft first, with what was there, and goes back before that. If you arranged the workspace since, it is yours and stays.
- **A panel without code and without commands goes into the workspace itself.** Settings that the agent gave become yours.
- **"Take it back" takes back both,** the tools with a commit and the arrangement, unless something of it was changed since. The draft is there again.
- "Save to the file" stays apart. Without "Keep", the draft waits, also for days.

**Rules that hold here too:**

- **A tool of yours with `commands` waits with "Open it"** where the agent put it, also when you [allowed the tool](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) before. A setting, or something that it follows, that the agent changed makes it wait again. What you arrange doesn't.
- **A tool that this conversation made goes by its yes,** as a preview anywhere: one for all commands of all tools that the conversation makes.
- **"Keep" of a workspace is no yes to commands,** because it names the tools and not what they run. A tool that is new asks once, with its first command. One that you allowed before stays allowed, as with any change by your agent.
- **Nothing moves under your hand.** A step waits while you drag, press or type in a panel, for two seconds at most, then it says that it waits. For half a second after something moved, no press counts there.
- **If the file or yours changes meanwhile,** the draft goes on, and a line says that "Keep" puts it in the place of what is there now. If it changes in the moment of "Keep", what is there stays, and you are asked to look again. A tool that you opened in a workspace waits again if a change from outside gives it something else. Two conversations about one workspace have a draft each, and meet each other in the same way.
- **It has an end:** 30 steps for one message of yours, 60 tries in an hour with those that are refused, 12 panels that are new, and 100 KB.
- **On a phone,** "Talk" and "Look" are one after the other, "Look" says how many changes are new, "Talk" says that an agent asks you something, and it never switches by itself. "Undo" and "Keep" are above the field. In a window as low as 568 pixels there is no room for both: what is made gets it then, and the field is only under "Talk". Whoever is writing keeps the field.

### How much room a panel gets

**Width.** A width that a person chose, in the file or by arranging, counts first. Without one, the tool says what it needs:

- **A tool is narrow, 300 pixels like a list, only if it selects something and follows no other tool.** The drawing of a factory and its text both follow the list and select a stage for each other: neither is a list, and in 300 pixels a file can't be read.
- **`wide: true` in `extension.yaml`** says that it needs room next to others: it starts with 700 pixels, enough for three columns, and takes twice as much of the free room as the others. A board selects something so that others can follow the ticket or run that you chose ([0070](0070-providers-and-connections.md)), and in 300 pixels would show one column at a time. So a panel with a `board` is wide without saying so, and `wide: false` takes that away.
- It's about room, and not a right. So it isn't in the list of what a tool may do, and changing it asks nobody.

**Height on Today.** A workspace can **flow** (`flows: true`): each column fills up on its own, and the page scrolls. Today is such a page, with two columns. On a phone the panels are one below the other, without tabs, in the order of `phone`, which is also the one that `Tab` goes. The grid of such a page has rows of one pixel, and the page measures each panel and says how many it spans, so that no panel moves in the page. A panel that you open there goes to the column with the fewest.

- **The tool says how high it is,** and the library does that by itself, so every tool can be on such a page without knowing about it ([Extending Flab](../extensions.md#how-high-a-panel-is)). Only the height goes out, as a number: a tool can make its own panel higher, up to the limit, and nothing else.
- A panel gets at most 560 pixels, and longer ones scroll inside. Flab remembers the last height of each tool, and `list` has `first: 5` to stay short.
- **Nothing that one sees moves while the page loads,** because a press would land on something else. The remembered height isn't enough for that: a tool that says how high “Loading…” is takes it away. So the library says the first height only with the first answers drawn, and the page keeps a panel out of sight, in its place and inert, until that one and those before it have said it. What is above the panels comes the same way. A question can wait long, such as for a connection that doesn't answer, up to 10 seconds. So after a second, a panel whose height the browser remembers is shown at that height, and those after it don't wait for it. The library says no other height in that time, so the remembered one stays. On a first visit there is none to keep, and after 6 seconds all is shown. A spinner or a reserved height would either change the look or be wrong for most days. The buttons of the heading follow the title ([0018](0018-layouts-and-themes.md#where-a-button-stands)), so they are seen together, once it is known which of them there are, and after the same 6 seconds at the latest. A phone has two buttons that are there from the start, “New work item” and “Commands”. What comes after them has a row of its own, because it grows as Flab answers and [would push them](../experiments/0106-the-buttons-that-a-late-link-pushed.md). Out of sight is `opacity`, because a frame with `visibility: hidden` isn't drawn, and can't measure itself.
- What Today shows is in [0019](0019-today.md).

### What a file can cause

A repository can be changed by others. Opening a workspace lets its file do this, and no more:

| | |
| --- | --- |
| Start Flab's tools and panels without code | Yes. They read what is in Flab, and send nothing anywhere. |
| Start tools of the repository | Yes, as an open one is loaded again after `git pull` today. They are isolated, and can do what their own file says. |
| **Start one that has `commands`** | **Not by itself.** Its place says which tool it is, which commands it has and what it is pinned to, with "Open it". Flab remembers that on this computer, until the file changes a tool or an input of any panel, or their order, or, with [0101](0101-shared-and-yours.md), a setting. |
| Ask a connection | Only one that you allowed, in the way that you allowed |
| Allow a command or a connection, run an action, start a run, send or answer something, open an address | Never. No field says such a thing. |

**Why commands are different:** you allowed a command for every value, for a tool that you open. Without this rule, a file could open that tool with a value that a stranger chose, and the command would run. If you put the tool there in the page, there is no question. The question of the command itself stays as it is.

- **"Open it" is for the whole wiring,** not only the tool's name and its inputs: every panel of the file, in its order, with its id, tool and inputs. An input that the file leaves open follows the first panel that selects such a thing, so another order can hand it other values. Titles, notes and sizes aren't counted. So any change of the wiring asks again, and only for tools with commands.
- An earlier yes counts again if the file goes back to that wiring.
- The rule is for the tool that runs, so also your copy of one of Flab's tools waits, if it has commands.
- A tool that you opened there yourself is no exception. Opening it is the yes for the wiring as it is then. If the file's wiring changes, it waits again, before it gets another value.
- The place that waits says the whole way to each value, with the names of the tools and not only the titles, which the file chose: the three nearest panels, and how many more there are.

**`title` and `note` are text of a stranger.** Hidden characters show as their code. Two workspaces with the same title also show their names.

**A tool can't read or change a workspace,** and there is no request for it. **An agent writes a file.** In a Flab repository it can do that like every program. If you ask for one in Flab, you see it as a preview with the same rules, and keep it or not ([0015](0015-three-ways-to-make-a-tool.md)). Flab's API takes changes only from its own page.

### New ones

A person makes a workspace in the page, empty, as a copy of one that they have, or from an example that Flab brings, with a name, a title and an icon. **It is yours first,** as an arrangement, and becomes a file with "Save to the file". An empty one says what to do with one button, "Add a panel", and starts in arranging.

- **Without a file, what a workspace is lives with what you arranged,** in `workspaces/<name>.json` of the data folder: its title, its icon, whether it flows or is joined, and the panels without code that you made for it, each as a file would write it. Nothing needs a Flab repository. Saving writes the file from this, and from then on the file counts, as for every other.
- **A copy takes what you see,** with your arrangement and your settings. A panel without code is copied into it, and is then its own.
- **The examples are the files of `examples/`,** taken in at build time, and only those that need no code of their own: "What others ask of you" and "One repository". One lands as a copy does, yours and on this computer. If it asks a connection that you don't have, Flab writes the example's file of it as your own. It lacks what is yours, so nothing is asked until you set it up and allow it, and the dialog says which one it is. A connection of that name that you have stays as it is. Removing the workspace leaves the connection.
- **A name is never taken over.** The file name comes from the title, with a number if a file, Flab, or one of yours has it. If a `git pull` brings a file with the name of one that you made and haven't saved, yours gets the next free name, with its panels, and says so. The file is what the old address shows.
- **"Make a panel" is in "Add a panel",** with the form of Tools, at the place that you chose. **A panel that runs no command goes into the workspace itself. One with a command becomes a tool in `tools/`,** because a workspace never holds anything that runs on your computer, and the form says which of the two and why. What you wrote in the form is kept until you save it, also when the tab is closed, and the workspace says so.
- **Panels made in the page are yours until saved,** like the place of a panel. Flab keeps each one, so that undo and "Bring it back" find it, at most 40 in a workspace.
- The form declares no settings. It keeps those that a file has.

### The list of workspaces

New ones come after Flab's own, before Tools. **"Workspaces"** in the navigation and in the commands changes the order, hides one, copies one and removes one. The order and what is hidden are yours, in `workspace-order.json` of the data folder, with a turn for two tabs. **Flab opens on the first one that isn't hidden,** which is Today until you change it. A phone shows the first three, and the others are in the commands. A hidden one is in the commands too. If something needs you in one of those that the bar of a phone has no room for, the button of the commands says how many and where, and so does the line that leads there.

- **One has to stay** to land on. If the only one that is shown is gone, Today is shown.
- **Flab's own can't be removed,** only hidden.
- **Removing one that has no file** takes it off the list. Nothing of it is deleted, and "Bring back" is in the same dialog.
- **Removing one with a file** is the commit from "History of the file", with its plan, and can be taken back there.

## Alternatives

| Option | Why not |
| --- | --- |
| **The format** | |
| Free places on a canvas, or a grid with coordinates | Hard to write by hand, a phone can't show it, and gaps and overlaps need rules |
| Only columns with panels | A wide panel above two others isn't possible, and tabs would come later as another format |
| A tree of rows and columns with equal rights | One arrangement could be written in many ways. Columns within `panels` can say the same. |
| Refuse a file with an unknown field | A file from a newer Flab would show nothing |
| Keep `studios/` | Two words for one thing, for ever |
| A library for docking panels | It brings a format and a way of moving of its own, and both have to be ours. We didn't try one. |
| **What is kept where** | |
| Every change goes into the file | A drag would change a file that others share, and make a commit or leave changes behind |
| Only differences of yours, on top of the file | Nobody could say what they get after both change |
| No layer for now, and keep whatever is open | Each map that you look at would become your workspace |
| **What a file starts** | |
| Ask before every tool that a file opens | People learn to press it, and only commands reach out of the frame |
| Ask before no tool | A stranger's value would reach a command that you allowed |
| **With an agent** | |
| An operation for each step of arranging | A model writes one file more surely than a row of steps, the file is checked already, and going back is the version before |
| A step of the person's before a workspace exists | "Put the runs beside it" is enough to say what is wanted |
| A commit for each tool in "Keep" | The second could fail after the first, and you would have half of what you saw |
| One draft for each workspace | A conversation that was left would hold it. "Keep" asks to look again instead. |
| Let the agent change yours, with undo | A step that nobody looked at would be in all of your browsers, and "only Flab's page changes yours" would be gone |
| The conversation as a panel of the workspace | The agent could take itself out, and it would be in what you keep |
| Show the agent what the panels show | Every ticket on the screen would be a text that steers it |
| One undo for each message, as Grafana has | "All but the last thing" is what people want to say |
| A yes for each change | The marks and the undo do that without stopping |
| Lock the workspace while the agent works | You would wait for a minute for each wish |
| **Width** | |
| Only a rule for panels, because Flab knows their block | A tool with code has a board as well, and Flab can't see which blocks it uses |
| The tool asks for a width while it runs | Everything would move when it opens, and a tool could push the others away |
| A width in pixels, or a smallest and a largest one | More to think about for whoever writes a tool. Nobody needed it yet. |
| Only the person decides | They will, with [step 18](../plans/wave-4-the-working-day.md#step-18-arranging). This is what a tool starts with. |
| `wide: true` on both the drawing and the text of a factory | With the list they would be wider than the screen |
| A third value of `wide` | One more thing to know, for what the connections already say |
| **Height on Today** | |
| One tool for all of Today | Nobody could remove or replace a part |
| Fixed heights in each `extension.yaml` | Wrong as soon as there is one row more, or a larger typeface |
| Parts of Today drawn by the page itself | Flab's own tools would have a shortcut |

## Consequences

- A dashboard is one file that can be read, copied and sent.
- Where columns fill up on their own, panels in one row don't begin at the same height. On Today, `phone` keeps the order that it had.
- With several tools side by side, a workspace can be wider than the screen, and scrolls. Connecting a list to another tool can give it more room.
- Flab changes lists in a file without losing comments ([part 5](../plans/wave-4-the-working-day.md#5-comments-in-lists)), which arranging needs. Where it can't, the plan names the comments that would go, as for other changes.
- A second person who gets a workspace with a command presses "Open it", and then allows the command.
- Close is for now, and removing is for good. "Keep" is there for who meant the second.
- The page asks for `reading-flow` so that `Tab` follows what one sees. A browser without it goes in the order in which panels were opened.

## Still open

- A panel that can't be shown has only "Close" outside of arranging. "Choose another" and "Remove" are under "Place" while arranging.
- `height: fits`, for a small panel above a large one in a workspace that doesn't flow.
- Settings of a panel can't be declared in the form of a panel.
- Sharing a workspace with its tools as one package. A workspace in an extension that you add only comes with "Make it mine" ([0072](0072-what-an-extension-is-made-of.md#what-can-be-added)).

## See also

[Step 18](../plans/wave-4-the-working-day.md#step-18-arranging) · [Extending Flab](../extensions.md#workspaces) · [0017](0017-tools-communicate-through-flab.md) · [0018](0018-layouts-and-themes.md) · [0035](0035-one-file-for-a-tool.md)
