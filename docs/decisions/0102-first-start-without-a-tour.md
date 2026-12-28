# 0102. A first start has no tour: empty places, a page to set up, and a conversation that you start

**Accepted** on 25 December 2026. For [step 20](../plans/wave-5-living-in-it.md#step-20-first-start).

## Context

Step 20 wants somebody to get a finished run by following the screen. Before an engine is found and signed in, there is no model that could guide. After that, a model's guide can be wrong or slow. [Every way of working](0081-every-way-of-working.md) has to stay possible.

Tours that are pushed at people are skipped and don't make tasks better, help that people start themselves is finished more often, and most checklists aren't finished ([research](../research/first-start.md), with how good each source is).

## Decision

1. **No tour over the page,** no cards, no video in Flab.
2. **Every empty place says what belongs there and has one button** that fills it.
3. **One page, "Setup",** without a model, in three parts: what is left to do, each with why; what Flab found on this computer and what is configured, each with its state and where it is from; and everything that can be added, each with what it is for and a button. It is in the navigation, with how many things are still to do, and can be left at any time.
4. **A conversation is offered,** never started by itself, because the person may want something else first. Its button says what it will do, and puts a prompt of Flab's into the field, where you read it and send it. It reads first, asks once with choices from the repository, does one small thing in a private copy, and stops. Sent as written, the conversation is called "A look at" and the product's name; with other words, after its first words like any conversation. In the same way, setting something up can be asked of an agent: a new factory, a product's checks or something that starts by itself. That conversation works in your [Flab repository](0055-where-a-conversation-works.md#your-flab-repository).
5. **"First steps" on Today** are six rows that are ticked by what happened, and closed with one press.

## Settled while building

- **Setup changes a repository, Git's settings and the command of an engine only in two steps.** First it shows each file before and after, then it does exactly that. A change made meanwhile gives a new difference. One value of Flab's own `settings.json` is [written in one step](#settings-in-one-step). In that file only the value that is set changes; every other byte stays, and a file that Flab can't read is left alone.
- **A product that is there is changed the same way:** its checks and its default factory. Comments and other fields of `product.yaml` stay. Flab refuses a file that it could only change by writing it anew, a link and one that may not be written.
- **A link is followed before the plan,** so the plan names the file that really changes. A file that may not be written, and a link that leads to nothing, are refused. For Git's file, Flab holds the same lock as Git while it writes.
- **Only a person on Flab's page** asks for any of it. A program with the token and a tool get no.
- **A folder is typed, or chosen in your system's folder dialog.** A page can't open one, but Flab runs on your computer and can, so "Choose…" beside the field has [a process of its own show it](0108-the-desktop-app.md#a-folder-dialog-besides-the-window). It only fills in the field, and what is in the field is checked like anything that you type. Only a person on Flab's page asks for it, one is open at a time, and stopping to wait, closing the page and ending Flab end it. Without a display, over SSH and in WSL, and where no program could show one, there is no button.
- **The field stays,** for who types or pastes, and the core suggests folder names, and nothing else from the disk. A folder that doesn't answer in three seconds suggests nothing.
- **Git's name is the first thing to do** if Git has none. Until then, what would commit says so and leads there, so nobody meets that refusal.
- **Flab makes a Flab repository only in an empty or a new folder,** with one commit in your name. A folder with a commit is used as it is.
- **For a product, Flab reads** `justfile`, `Makefile`, `package.json`, `Cargo.toml` and the files of a CI as a hint, and suggests checks. Nothing from the folder runs, and Git fetches nothing that is missing there. If the folder's own Git settings name programs, such as a filter, the plan shows each command, because Git can run it once Flab works there. A folder without Git or without a commit gets the words for what to run.
- **Whether an engine answers** is tried only on a press: it starts, opens one session and ends. It works in an empty folder in Flab's data, because engines also read settings in the folders above, and anybody can write into the one for temporary files. The session is deleted again if the engine offers that over ACP. No model is asked, so it says nothing about a sign-in that has run out, and the row says so. A failed try says why in one sentence, and keeps what Flab and the engine said, each line once, for who looks into it.
- **The usual engine is one that you have.** While `settings.json` names no engine for new conversations or for making tools, it is a built-in one that is found and answered its last check, or else one that is found, or else OpenCode. Of two, OpenCode comes first. The core decides it, so the page, the commands, the end of the day and the making of tools agree. An engine that the file names always counts; if it isn't there, Setup has that as a thing to do, with a button that uses another.
- **A model and its engine are kept together,** because a model is written as one engine calls it. While the file names a model and no engine, the engine is OpenCode, whatever was checked: until there was a usual engine, such a model could only be meant for it. If OpenCode isn't there, Setup says that the model has no engine of its own, and its button for another engine also takes the model out. Saving a model writes the engine in effect with it, and choosing another engine takes the model out. The page says both, and one Undo takes both back. This is about the older `conversation.model` and `tool_maker.model`: the [usual model of each engine](0101-shared-and-yours.md#the-model-of-each-engine) is named after its engine, and stays when you choose another.
- **What Flab found is said with where it is from:** the path of each engine's program and whether `settings.json` names its command, the file of Git's settings, the files of a product and of a connection, and the programs that connectors start. Saying it starts nothing but Git.
- **The factory that comes with Flab** is written into your Flab repository, in a commit that you see first: one worker with your product's checks, and then you accept or send back. It is called `first`, or `first-<product>` if `first` does something else.
- **Setup never comes to the front by itself.** The navigation, "First steps" and, on a phone, a link on Today lead there, as do Runs and Factories without a product, Settings and the commands. Its old address, and its old name in the commands, still do.
- **"First steps"** say in two sentences what Flab does, and name what it found. Their rows are what is still to set up, a look in a conversation and a run that succeeded. Only the step that can be done now has a button; the others say what they wait for. They end once there are a product, a conversation and a successful run, or when you close them. That is kept in Flab's data folder, so it holds in every browser.
- **An address can name a folder to add,** `#setup/add-product/<folder>` with the folder percent-encoded. Setup only fills it into the form for a new product, and reads and writes nothing until you press, because anybody can write an address. A folder that is a product already, or is inside one, leads to that product, and the core answers with the product's name and nothing else about the disk.
- **What an address names is compared as text.** Even to look where a path leads can reach another computer, such as with an automounter, and a link on any web page can name one. So nothing at the named path is touched. The core compares it with the folders of your products, as the settings write them and as they resolve, and with what is below them. `~`, `.`, `..` and a `/` at the end are handled as text. A link that leads into a product from outside isn't recognised. `flab <folder>` resolves the folder before it opens the window, so this is enough for it. A path that you typed and sent with a press is followed as before: the request says so, and without that nothing is touched.
- **A window can be opened on a folder,** with `#folder/<folder>`, which the desktop app opens for `flab <folder>`. It is untrusted text like the one above, and by itself it changes nothing beyond its own window. What a new window begins with changes only by a choice of yours. If the folder is a product or inside one, the window is about that product: it opens on Work, the product is chosen for new conversations, runs and work items, and the title is its name, such as "shop · Flab". Otherwise Setup opens once with the folder filled in, and the window becomes the product's when it is added. A choice in the page works as before. The window keeps what it was opened on and what was chosen over a reload, and another window doesn't change it. A window that has chosen nothing begins with what was chosen last in any. The draft of a new conversation is still shared by the windows of one browser.
- **Only what Flab does is offered.** Nothing under "Add something new" adds an automation of a product, because Flab doesn't start one yet ([0021](0021-triggers-in-products.md)); the end of your day is offered, which it does.
- **What is stored** is only yours ([0101](0101-shared-and-yours.md)): what each engine said last, and that "First steps" are closed.

## Setup was "Get ready"

The first page was a row for each thing to get ready. A row that was fine stayed folded, so nobody saw what Flab had found, and nothing said what else can be set up: a product's checks, a connection, something that starts by itself. Settings were a dialog for the look, while the values of `settings.json` sat among the rows. So one page is now for what is there and what can be added, and Settings is a page of its own for how Flab behaves. Both have an address.

## Settings in one step

Settings changes the engine of your conversations and of making tools, the [usual model of each engine](0101-shared-and-yours.md#the-model-of-each-engine), after how many minutes an engine ends, and your daily file. Setup changes the engine of new conversations too. Each change writes at once, and the answer has the value before and after, so the page can offer Undo. Undo says which value it takes back, and nothing is written if the file says another one by then. "Use the usual one" takes the value out of the file. A value that is written freely is saved with its button or on leaving the field, never letter by letter. A recommendation stands at a setting only where something was measured ([0061](0061-a-conversation.md)). The theme and the place of the navigation are on the same page, and stay in the browser.

These need no before and after first, because each is one value of one file that is only Flab's and only yours ([0101](0101-shared-and-yours.md)): the page shows the value itself, nothing is committed, no program changes, and Undo restores it. What goes into a repository, into Git's settings or into `engines` stays in two steps: others get it, another program reads it, or it decides what runs on your computer. So there is no one-step way to set an engine's command. The [entry in the applications menu](0108-the-desktop-app.md#in-the-applications-menu) is one press, although the desktop reads it and starts what it names: both files are inside of Flab, it names the Flab that serves the page, nothing in a request says what is in them, and the same button takes them out.

It is as strict as the two steps otherwise: only a person on Flab's page, a link is followed, a file that may not be written or can't be read is left alone, and a value that doesn't fit is refused with what would.

## Alternatives

| Option | Why not |
| --- | --- |
| A wizard with steps | One path for everybody, and clicked through without being read |
| Only the conversation | Nothing to show before a sign-in, which is where people get stuck |
| Only empty places | Nobody finds what a factory and a run are for |
| An interface that a model generates for the start | Slow, different each time, and nobody can help with it or test it |
| A demo project for everybody | It isn't theirs, and it can stay mixed with real things. It may come later for those who have no repository. |

## Consequences

- What is built first helps people who use Flab already: the empty places and the button.
- The prompt is part of Flab and has to be measured with real models, again when it changes.
- Flab can't know whether a first conversation was any good. We watch people, as step 20 says.
- The first run of a factory is the last of the "First steps", after a result that the person can keep.
- There is no example repository at first. Whether one is worth its upkeep is open, and so is which factory comes with Flab.

## See also

[0055](0055-where-a-conversation-works.md) · [0028](0028-shape-of-blocks.md#a-block-in-an-answer-is-text) · [0101](0101-shared-and-yours.md)
