import type { AgentRow } from './blocks/agents-tree.ts'
/** What the core returns, as JSON. The names are the core's own. See `crates/flab-core/src/model.rs`. */

/** Points at one thing in the shared model. */
export interface Ref<K extends string = string> {
  connection: string
  kind: K
  id: string
  /** Set when the exact version matters. */
  revision?: string
  /** The entry of a conversation to show, by its number, such as where a search found words. */
  at?: number
  /**
   * With `flab.show` and the conversation that your panel shows: opens its change beside it, at this
   * file.
   */
  file?: string
}

/** What reading a reference of each of Flab's own kinds returns. See `SharedRecord` for all others. */
export interface Kinds {
  'flab/product': Product
  'flab/work': Work
  'flab/run': Run
  'flab/conversation': Conversation
  'flab/evidence': Evidence
  'flab/ticket': TicketWithText
  /** Only today's, with the id `today`. */
  'flab/day': Day
  'flab/factory': Factory
  /** A connection that gives agents, with all that it has. Reading it has Flab ask the service. */
  'flab/connection': ConnectionAgents
  /** Only to point at, such as to select it. Its id is the factory and the stage: `feature/build`. */
  'flab/stage': never
  /** Only to list. */
  'flab/automation': never
  /** A note of a product. Its id is `<product>/<name>`. */
  'flab/note': ProductNote
}

/** What a list of each of Flab's own kinds has in it. */
export interface Lists {
  'flab/product': Product
  /** The newest first: all, those of a product, or those below a work item. */
  'flab/work': Work
  /** The newest first, of one product or work item, or all. */
  'flab/run': RunSummary
  /**
   * The newest first, at most 50: all, those of a product, or those that work on a work item or on
   * one below it.
   */
  'flab/conversation': ConversationSummary
  /** Of all connections, up to 1,000. `query` also says how each connection is. */
  'flab/ticket': Ticket
  /** Those in the Flab repository, by name. */
  'flab/factory': FactorySummary
  /**
   * The connections that give agents, by name. Of a conversation: what each has for its map, which
   * is nothing unless its record has a start call there.
   */
  'flab/connection': ConnectionAgents
  /**
   * What starts without the person, by where it is read: their own, each connection that says it,
   * and what products declare. Listing it has Flab ask those connections.
   */
  'flab/automation': AutomationSource
  /**
   * The notes of all products, by product and name. Of a `flab/search` with words as its id: those
   * that have all of them somewhere.
   */
  'flab/note': ProductNoteSummary
}

/** A note of a product in a list. It is the file as it is now. */
export interface ProductNoteSummary {
  ref: Ref<'flab/note'>
  name: string
  product: string
  /** Those of its product. */
  repository: string[]
  title: string
  about?: string[]
  /** With one, the note is a decision. */
  question?: string
  answer?: string
  /** The file isn't committed like this. */
  uncommitted?: boolean
  /** How many mistakes it has. With one, no agent gets it. */
  mistakes: number
  /** How many files that it is about changed since somebody confirmed it. Missing if Flab can't tell. */
  files_changed?: number
}

export interface ProductNote extends ProductNoteSummary {
  /** Where the file is in the Flab repository. */
  file: string
  /** Addresses of where it came from. */
  from?: string[]
  options?: string[]
  /** The Markdown below the fields. */
  text: string
  /** Stands for the file as it is. Missing if it can't be read. */
  base?: string
  /** When the oldest commit that it was confirmed at was made. */
  confirmed?: string
  /** The files that it is about that changed since. `now` is the new name of a renamed one. */
  changed?: { repository: string; path: string; now?: string }[]
  /** The entries of `about` that match no file. */
  unmatched?: string[]
  /** Why Flab can't tell whether files changed. */
  unsure?: string
  /** "Still right" would change the file. */
  may_confirm?: boolean
  problems?: NoteProblem[]
  warnings?: NoteProblem[]
  /** The commits that changed it, the newest first. */
  history?: { commit: string; by: string; at: string; message: string }[]
}

export interface NoteProblem {
  line: number | null
  message: string
  fix: string
}

/**
 * Something of a kind that a tool added, such as `acme/note`. Any tool can have written it, so look
 * at what is in `data` before you use it.
 */
export interface SharedRecord<K extends string = string> {
  ref: Ref<K>
  data: Record<string, unknown>
  /** Goes up with each change. `change` and `remove` need the one that you saw. */
  revision: number
  created?: string
  created_by?: Asker
  changed?: string
  changed_by?: Asker
  /** What is wrong with its file. */
  problems: string[]
}

export type Read<K extends string> = K extends keyof Kinds ? Kinds[K] : SharedRecord<K>
export type Listed<K extends string> = K extends keyof Lists ? Lists[K] : SharedRecord<K>

/** What a tool told the others. */
export interface Published {
  id: string
  at: string
  by?: Asker
  /** Such as `acme/note.finished`. */
  event: string
  about: Ref
  data: Record<string, unknown>
}

/** How the tool that brings a kind describes it. */
export interface KindDescription {
  title: string
  /** The fields for a list. The first one is the name of the thing. */
  row: string[]
}

/**
 * - `outdated`: someone else changed it after the revision that you saw. Nothing happened. Read it
 *   again, and decide then.
 * - `refused` and `unknown` are as in `ActionResult`.
 */
export type WriteResult =
  | { result: 'done'; ref: Ref; revision: number }
  | { result: 'outdated'; reason: string }
  | { result: 'refused'; reason: string }
  | { result: 'unknown'; reason?: string }

/** Actions of Flab that a tool can request: what each one acts on, and what else it needs. */
export interface Actions {
  /**
   * Goes on from here in a second conversation, which has the history up to the message `before` and
   * its own copy of the files as they were then. Without `before`, it goes on from now, or while a
   * turn runs, from before that turn: then it opens beside this one, for a question on the side.
   * `text` is put into its field, and nothing is sent. This one isn't changed. Ask for it only if
   * `harness.operations.go_aside` says `can`. Needs `flab/conversation` in `reads`, or an input of that
   * kind.
   */
  'flab/conversation.aside': {
    target: 'flab/conversation'
    values: { before?: string; text?: string }
  }
  /**
   * Goes back to before this message of the person: the engine forgets it and what came after, and the
   * files that its turns changed are as they were. `text` is put into the field if that is empty.
   * With `undo` in the place of `before`, the id of one in `backs`, that is undone. Ask for it only if
   * `harness.operations.go_back` says `can`. Needs `flab/conversation` in `reads`, or an input of that
   * kind.
   */
  'flab/conversation.back': {
    target: 'flab/conversation'
    values: { before: string; text?: string } | { undo: string }
  }
  /**
   * Puts a text into the field where the person writes, if this conversation is open and the field is
   * empty, or still has exactly the text that your tool put there before and that you name in
   * `instead`. Nothing is sent. Flab says next to it which tool it is from. Needs
   * `flab/conversation` in `reads`, or an input of that kind.
   */
  'flab/conversation.draft': {
    target: 'flab/conversation'
    values: { text: string; instead?: string }
  }
  /**
   * Puts what the person wrote about something at the field of this conversation, such as on some
   * lines of a change. They see it there, and it goes with their next message. Nothing is sent. Call it
   * right after they pressed something for it. Another one with the same `key` takes its place, and an
   * empty `comment` takes it away. Without a `comment`, only `text` goes along, such as a passage that
   * they chose. `title` is one line that says what it is about, such as a file and its line, and `text`
   * has what it is on. `at` is the number of the entry of the conversation that it is from, and a press
   * there leads to it. `flab.watchComments` says which comments are still there.
   * Needs `flab/conversation` in `reads`, or an input of that kind.
   */
  'flab/conversation.comment': {
    target: 'flab/conversation'
    values: { key: string; title: string; text: string; comment?: string; at?: number }
  }
  /**
   * Stops one agent that the main agent of this conversation, or one below it, started. The others go
   * on. Only an agent whose `can` has `stop`, and not the main one. Call it right after the person
   * pressed something for it. Flab asks them first, unless the tool is its own. `stop` of the agent
   * says how far it is.
   * Needs `flab/conversation` in `reads`, or an input of that kind.
   */
  'flab/conversation.stop_agent': {
    target: 'flab/conversation'
    values: { agent: string }
  }
  /**
   * Opens Flab's form for a new panel, with this `query` and `show` as JSON. Only runs, work items and
   * products. Only the person can save there.
   */
  'flab/panel.make': {
    target: 'flab/conversation'
    values: { title: string; query: string; show: string }
  }
  /**
   * Keeps what somebody types as the draft of `factory.yaml`, so that it survives a reload. Read the
   * factory again for what is wrong with it. `revision` is the one of the factory that you saw, and
   * one more after each `done`, so send the next one only after the answer. Without `text`, the draft
   * goes away. `base` is that of the file that the draft started from.
   */
  'flab/factory.draft': {
    target: 'flab/factory'
    values: { revision: number; text?: string; base?: string }
  }
  /**
   * Saves the draft as a commit, or without a draft, what is in the file and not committed. The person
   * sees it first, and only they can agree. `done` means that it is committed.
   */
  'flab/factory.save': { target: 'flab/factory'; values: { revision: number } }
  /**
   * Opens Flab's form for a note of a product. Only the person can commit there. With the id
   * `+<product>` or `+`, it is a new one.
   */
  /**
   * Opens Flab's form. A new one, `+<product>`, can begin with these, `options` and `from` one on each
   * line. `renamed_from` and `renamed_to` put the new name of a file into `about` of an existing one.
   */
  'flab/note.edit': {
    target: 'flab/note'
    values?: {
      title?: string
      text?: string
      question?: string
      options?: string
      answer?: string
      from?: string
      renamed_from?: string
      renamed_to?: string
    }
  }
  /** "Still right". Flab asks before it commits. */
  'flab/note.confirm': { target: 'flab/note' }
  /** Flab asks the person first. */
  'flab/run.cancel': { target: 'flab/run' }
  /**
   * Opens Flab's form to start a run from a work item. The person chooses the rest there, and starts
   * it. `done` means that they did.
   */
  'flab/run.start': { target: 'flab/work' }
  /**
   * Opens Flab's form for the links of a work item, where the person adds and removes them. `done`
   * means that they saved.
   */
  /** Opens Flab's form for the notes of products that are put on a work item. */
  'flab/work.attach': { target: 'flab/work' }
  'flab/work.link': { target: 'flab/work' }
  /**
   * Opens Flab's form for a new conversation that works on a work item. The person writes and sends
   * the first message there. `done` means that the form is there, and not that they sent it.
   */
  'flab/conversation.start': { target: 'flab/work' }
  /**
   * Opens Flab's form to check a pull request from elsewhere here. The form says whose code it is,
   * and only the person can start it there. `done` means that they did. Needs `flab/ticket` in
   * `reads`, or an input of that kind.
   */
  'flab/branch.check': { target: 'flab/ticket' }
  /**
   * Opens Flab's form for the notes of a goal. There the person writes them, says whether the
   * conversations on it may, and goes back to a version. `show` says what they see first. `done` means
   * that they changed something.
   */
  'flab/work.notes': { target: 'flab/work'; values?: { show?: 'text' | 'writers' | 'versions' } }
  /** Goes on with a run whose runner is gone. */
  'flab/run.resume': { target: 'flab/run' }
  /** `question` is its `id`, so a late answer can't end up at another one. */
  'flab/run.answer': {
    target: 'flab/run'
    values: { question: number; answer: string; message?: string }
  }
  /**
   * Makes a work item from anything, such as a ticket or an entry of a log. The first line of the text
   * is its title. Flab shows the person all of it first.
   *
   * The item says what it was made from: the thing that you name, and its `url` on the web if you give
   * one. If there is an item from the same thing already, Flab offers to open that one.
   */
  'flab/work.create': { target: string; values: { text: string; product?: string; url?: string } }
  'flab/work.change': { target: 'flab/work'; values: WorkValues }
  /** Closing never stops a run. */
  'flab/work.close': { target: 'flab/work' }
  'flab/work.reopen': { target: 'flab/work' }
}

/** What to change in a work item. What you leave out stays as it is, and an empty text removes it. */
export interface WorkValues {
  /** The one that you saw. If one of these fields changed after it, the result is `outdated`. */
  revision: number
  text?: string
  product?: string
  /** The id of the work item that it is below. There are two levels. */
  part_of?: string
  next_step?: string
  waiting_for?: string
  /** What `waiting_for` is. A text if you leave it out. */
  waiting_type?: 'person' | 'deployment' | 'date' | 'text'
  /**
   * `2026-12-24`, or in words, such as `tomorrow at 10`. So is a date to wait for. Flab refuses what it
   * can't read, and says why.
   */
  look_again?: string
  /** Of the agents that work on it, what they do. A person's press links them to it. */
  agents?: ('asking' | 'working' | 'stopped')[]
  /** Their engines and factories. */
  worked_by?: string[]
}

/**
 * - `refused`: nothing happened, and `reason` says why.
 * - `declined`: Flab asked the person, who chose not to.
 * - `outdated`: only for `flab/work.change`. Someone else changed one of the same fields after the
 *   revision that you saw. Nothing happened. Show the person both, and let them decide.
 * - `unknown`: Flab can't tell whether it happened, because the reply was lost or it failed half way.
 *   Don't repeat it. `watch` runs again when Flab knows more.
 */
export type ActionResult =
  | { result: 'done' }
  | { result: 'refused'; reason: string }
  | { result: 'declined' }
  /** `revision` is the one that `flab/work.change` was refused against. */
  | { result: 'outdated'; reason: string; revision?: number }
  | { result: 'unknown'; reason?: string }

/** For an action that a tool added. `failed`: it was tried and didn't work. */
export type AddedActionResult = ActionResult | { result: 'failed'; reason: string }

/**
 * How a command from `commands` in `extension.yaml` ended. `output` is what it printed, and `errors`
 * is what it wrote as errors or warnings. Every result but `done` has a `reason` to show.
 *
 * - `failed`: it ended with another `code` than 0. Without a code, it didn't start.
 * - `stopped`: Flab ended it, because its time was over, it printed too much, or the tool or the
 *   person didn't want it any more.
 * - `declined`: the person doesn't allow it.
 * - `refused`: it didn't run.
 * - `unknown`: Flab stopped answering, so nobody knows how far it came.
 */
export type CommandResult =
  /** `at` is when it ended, in milliseconds since 1970, if that isn't just now. */
  | { result: 'done'; output: string; errors: string; at?: number }
  | { result: 'failed'; reason: string; code: number | null; output: string; errors: string }
  | {
      result: 'stopped'
      reason: string
      by: 'time' | 'output' | 'tool' | 'person'
      output: string
      errors: string
    }
  | { result: 'declined' | 'refused' | 'unknown'; reason: string }

export interface Product {
  ref: Ref<'flab/product'>
  name: string
  /** The one used unless another is chosen, such as `feature@4f1c2ab`. */
  factory?: string
  /** Whether this computer has a copy of its repository. Without one, no run can start. */
  repository_known: boolean
  /** What a person has to repair before a run can start. */
  problems: string[]
  /** The newest first. */
  runs: Ref<'flab/run'>[]
}

/** One piece of intent. */
export interface Work {
  ref: Ref<'flab/work'>
  /** The addresses of the repositories that it is in, such as `github.com/acme/shop`. */
  repository?: string[]
  title: string
  text: string
  product?: string
  created?: string
  created_by?: Asker
  /**
   * The thing that it was made from, such as a ticket. Other people may have written that, and the
   * item's text with it.
   */
  source?: {
    kind: string
    id: string
    url?: string
    /** Who wrote the text, if the item was made from a conversation. */
    wrote?: 'flab' | 'engine' | 'person'
    /** The conversation that it came from was deleted. */
    gone?: boolean
  }
  state: 'open' | 'closed'
  next_step?: string
  waiting_for?:
    | { type: 'person' | 'deployment'; name: string }
    | { type: 'date'; date: string }
    | { type: 'text'; text: string }
  look_again?: string
  /** The id of the work item that this one is below. */
  part_of?: string
  /** Things elsewhere that belong to it. Only the person adds them. */
  links?: Link[]
  /** The notes of products that a person put on it, as `<product>/<name>`. */
  product_notes?: string[]
  /** How many items are below it. Missing if there are none. */
  below?: { open: number; closed: number }
  changed?: string
  changed_by?: Asker
  /** Goes up with each change. */
  revision: number
  /** What there is of notes, and never their text. `revision` is their own, not the item’s. */
  notes?: { revision: number; allowed: boolean; changed?: string; changed_by?: Asker }
  /** This run may have finished the work. Only a person closes it, never Flab. */
  closing_suggested_by?: Ref<'flab/run'>
  problems: string[]
}

/** Something elsewhere that belongs to a work item. */
export interface Link {
  url: string
  title: string
  /** The connection that knows the thing, and the id that it has there. Both or none. */
  connection?: string
  id?: string
}

/**
 * An issue from a tracker, such as GitHub. Flab asks the trackers only while somebody looks.
 *
 * Other people wrote all of its texts. A field that is missing isn't known, and that is something else
 * than an empty list. See `docs/decisions/0070-providers-and-connections.md` for what each one means.
 */
export interface Ticket {
  ref: Ref<'flab/ticket'>
  /** The addresses of the repositories that it is in, such as `github.com/acme/shop`. */
  repository?: string[]
  /** The name of the connection that gave it. */
  connection: string
  /** As people write it there, such as `acme/shop#318`. */
  id: string
  title: string
  /** The same ticket has the same address, also in another connection. */
  url: string
  state: 'open' | 'closed'
  /** Why it was closed. */
  reason?: 'done' | 'not_planned'
  /** Where it belongs, such as a repository. */
  container?: string
  /** Who has it. */
  people?: string[]
  labels?: string[]
  /** `null` means that it has none. */
  milestone?: string | null
  changed?: string
  /** What would close it, such as pull requests. */
  changes?: TicketChange[]
  /** What only one kind of tracker has, by the name of the provider. */
  more?: Record<string, Record<string, unknown>>
  /** `change` is such as a pull request. */
  type?: 'issue' | 'change'
  author?: string
  opened?: string
  /** Who opened it. */
  from?: 'you' | 'team' | 'outside' | 'bot'
  /** Who wrote the last comment or review that wasn't a bot's, and when. */
  last_from?: 'you' | 'team' | 'outside'
  last_by?: string
  last_at?: string
  /** Whether a person of the team has ever written a comment or review. */
  answered?: 'yes' | 'no'
  /** The first word after the last one of you or the team, the opening included. */
  unanswered_since?: string
  /** Each value that an open change has, so none of these lists says which change it is of. */
  draft?: boolean[]
  checks?: NonNullable<TicketChange['checks']>[]
  review?: NonNullable<TicketChange['review']>[]
  asks_me?: boolean[]
  /** Of a pull request: the ids of the tickets that it closes. `[]` is none. */
  closes?: string[]
  /** Of a pull request: the branch with its changes, and the repository of that branch. */
  branch?: string
  branch_repository?: string
  /** Of a pull request: its newest commit, and whether the branch is in another repository. */
  commit?: string
  fork?: boolean
  /** The address of the session of Claude that it names. Anybody can write it. */
  session?: string
  /** The run of Flab that left its branch: the one that left this commit, or else the newest. */
  made_by_run?: string
  /** Who made a pull request, and how Flab knows. Only a `report` is known. */
  made_by?: 'forkline' | 'claude' | 'flab'
  made_by_from?: 'report' | 'run_branch' | 'link' | 'branch'
  /** The work item that was made from it, and what the person noted there. */
  work?: 'open' | 'closed'
  next_step?: string
  waiting_for?: string
  look_again?: string
  /**
   * What the product's checks said here about the `commit` that it has now. `unknown`: they ran, and
   * not all of them have a result. `older`: they only ran for another commit. Missing if they never
   * did.
   */
  checked_here?: 'passed' | 'failed' | 'unknown' | 'older'
  /** The id of the run that says so. */
  checked_here_run?: string
}

/** With what somebody wrote in it, as Markdown. */
export interface TicketWithText extends Ticket {
  text?: string
  /** There is more of it at its address. */
  text_is_cut?: boolean
}

export interface TicketChange {
  id: string
  url: string
  state: 'open' | 'merged' | 'closed'
  draft?: boolean
  review?: 'waiting' | 'approved' | 'changes_wanted'
  checks?: 'none' | 'running' | 'passed' | 'failed'
  /** Whether the person made it. */
  mine?: boolean
  /** Whether it waits for a review of the person. */
  asks_me?: boolean
}

/** A connection, as far as a tool knows it. Flab shows the person the rest below the tool. */
export interface TicketConnection {
  name: string
  title: string
  /**
   * - `broken`: something in its files is wrong.
   * - `asks`: a person has to allow it first.
   * - `asking`: nobody knows anything yet.
   * - `failed`: the last time it didn't work. There can be tickets from before.
   */
  state: 'broken' | 'asks' | 'asking' | 'ready' | 'failed'
  /** How many tickets Flab has of it. */
  count: number
  /** How many there are besides. */
  more: number
  /** When it answered last. */
  at?: string
  /** It asked to be left alone until then. */
  wait_until?: string
  /** It gives pull requests, and only open ones, so merged and closed ones are never seen. */
  only_open?: boolean
  /**
   * A program that its connector starts is missing or not signed in, and how to get it, in the
   * connector's words. Nothing else of an error is said to a tool.
   */
  why?: string
}

/**
 * What Flab understands of the person's own file for today: the lines below two headings. It's private,
 * so don't store it or show it anywhere else. Flab only reads it, and tells you when it changes and
 * when another day begins. See `docs/decisions/0019-today.md#the-daily-file`.
 */
export interface Day {
  /** Its id is the date. */
  ref: Ref<'flab/day'>
  /** Such as `2026-12-24`, where the person is. */
  date: string
  /**
   * - `unset`: the person hasn't told Flab about such a file.
   * - `missing`: there is none for today.
   * - `unreadable`: Flab can't use it, and `problem` says why.
   *
   * Flab shows the person which file it is, and what to do about it, below your tool.
   */
  state: 'unset' | 'missing' | 'unreadable' | 'ready'
  problem?: string
  /** By their time. `readWhen` reads `start` and `end`. */
  agenda: { title: string; start: string; end?: string }[]
  /** In the order of the file. One can become a work item with `flab/work.create`. */
  tasks: DayTask[]
  /** Whether the file has a heading for each of them. */
  has_agenda: boolean
  has_tasks: boolean
  /** How many lines aren't here, because there are too many. */
  left_out: number
}

export interface DayTask {
  /** The same as long as the day and the words are the same. */
  ref: Ref<'flab/day'>
  title: string
  done: boolean
}

/** One change of a work item, with what it said before. */
export interface WorkChange {
  /** The revision that it made. */
  revision: number
  at: string
  type: 'work.created' | 'work.changed'
  by?: Asker
  /**
   * By the name that the field has in `Work`. Without `before`, it had no value. Without `after`, it
   * was removed.
   */
  fields: Record<string, { before?: unknown; after?: unknown }>
}

/** `unknown` means that its runner is gone and it didn't end. It can be resumed. */
export type RunState = 'queued' | 'running' | 'waiting' | 'finished' | 'unknown'

/** A run, as shown in a list. Times are ISO 8601. */
export interface RunSummary {
  ref: Ref<'flab/run'>
  /** The addresses of the repositories that it is in, such as `github.com/acme/shop`. */
  repository?: string[]
  title: string
  state: RunState
  /** Only while it's waiting. */
  question?: Question
  /** Only for finished runs, like the next two. */
  result?: 'succeeded' | 'failed' | 'cancelled'
  reason?: string
  cancelled_by?: Asker
  work?: Ref<'flab/work'>
  product?: string
  /** An agent makes or changes this tool, instead of working on a product. */
  tool?: { name: string; new: boolean }
  /** It works on this branch or pull request from elsewhere, and has no `work` unless one was made from it. */
  of?: CheckedBranch
  /**
   * What all checks of the product say about the commit in `of`, and about no other one. `unknown`: at
   * least one has no result, and none failed.
   */
  checked_here?: 'passed' | 'failed' | 'unknown'
  /** With the full hash of its commit, such as `feature@4f1c2ab...`. */
  factory?: string
  /** The full hash of the commit it started from. */
  commit?: string
  created?: string
  started_by?: Asker
  ended?: string
  /** What is wrong with its record, so that nobody mistakes the rest for the whole truth. */
  problems: string[]
}

/** A branch that somebody else may have written, as it was when the person looked at it. */
export interface CheckedBranch {
  /** Such as `github.com/acme/shop`. */
  repository: string
  /** `refs/heads/<branch>` or `refs/pull/<number>/head`. */
  ref: string
  commit: string
  /** The address of the pull request. */
  url?: string
  /** Who opened the pull request, and not who wrote what is in it. */
  opened_by?: string
  /** `unknown` counts as a stranger. */
  from: 'you' | 'team' | 'outside' | 'bot' | 'unknown'
  /**
   * The repository that has the branch, if it is another one, such as `robin/shop`. If it isn't of
   * whoever opened it, it counts as a stranger's, whatever `from` says.
   */
  branch_repository?: string
}

/** Everything that is known about a run. */
export interface Run extends RunSummary {
  /** What its workers got of the goal that its item is for, as it was when the run started. */
  goal?: { ref: Ref<'flab/work'>; title: string; notes_revision: number; text: string }
  /** The first stage of its factory. */
  start?: string
  /** The stages of its factory, in the order they were written, also those it never got to. */
  stages: RunStage[]
  usage: Usage
  /** Those of its factory, or the ones that it was started with. Missing if they can't be read. */
  limits?: RunLimits
  allowed?: RunAllowed
  /** In the order they happened. A stage appears again each time work comes back to it. */
  visits: Visit[]
  /** Every question that was answered, in order. */
  answers: Answered[]
  /** When a question was open, in order. The one that is still open has no end. */
  asked?: { state: 'asking'; from: string; to?: string }[]
  /** Each time that someone had it go on after its runner was gone. */
  resumed: { at: string; by: Asker }[]
  /** The result in the product's repository. */
  branch: { name: string; commit: string } | null
  /** Actions that started and whose result was never seen. */
  unknown: string[]
  /** Files in the diff that are binary or larger than 1 MB. Empty when there are none. */
  warning: FileWarning[]
  /** What happened in the visit that led to a limit question. Empty when there is none. */
  context: ContextEntry[]
}

/** A file in the diff that is binary or larger than 1 MB. */
export interface FileWarning {
  /** The name of the file, with control characters shown as escape codes. */
  name: string
  /** Its size in bytes, or null if unknown. */
  size: number | null
  /** Whether the file is binary. */
  binary: boolean
}

/** What happened in the visit that led to a limit question. */
export interface ContextEntry {
  /** The stage whose visit led to the question. */
  stage: string
  /** What the worker said last, if it was a worker stage and it said something. */
  said?: ShownText
  /** Checks that failed, with the end of their output. */
  failed_checks: FailedCheck[]
}

/** A piece of text from an agent or a command, shown with control characters as escape codes. */
export interface ShownText {
  /** The text, possibly shortened. */
  text: string
  /** Whether the text was shortened. */
  shortened: boolean
  /** Where the whole text is, if it was shortened. Relative to the run folder. */
  full_at?: string
}

/** A check that failed, with the end of its output. */
export interface FailedCheck {
  name: string
  output: ShownText
}

export type RunStage = {
  name: string
  /** `to` is another stage, `done` or `stopped`. */
  next: { outcome: string; to: string }[]
} & (
  | { type: 'worker'; worker: string; engine: string; model?: string; checks: string[] }
  | { type: 'checks'; checks: string[] }
  | { type: 'run'; command: string }
  | { type: 'ask'; question: string }
  | { type: 'foreman'; foreman: string; workers: string[] }
)

/** Something a person has to decide before the run can go on. */
export interface Question {
  id: number
  /** The factory asks, a limit was reached, or something broke. */
  about: 'stage' | 'trouble' | { limits: ('cost' | 'tokens' | 'time' | 'visits')[] }
  stage: string
  text: string
  options: string[]
}

export interface Answer {
  answer: string
  message?: string
  by?: Asker
}

export type Answered = Answer & { question: Question; at: string }

export interface Visit {
  stage: string
  /** `finished` without an outcome means that the run ended first. */
  state: 'running' | 'waiting' | 'finished' | 'unknown'
  started?: string
  /** When it had its outcome, or the run ended. */
  ended?: string
  outcome?: string
  /** Missing if a person decides. */
  seconds?: number
  /** Missing if no engine worked on it. */
  usage?: Usage
  /** Its agent began without Flab's tools, because the engine didn't take them in time. */
  without_tools?: boolean
  /** The last message of each engine turn. */
  said?: string[]
  /** What its agent asked leave for and didn't get. */
  refused?: string[]
  answer?: Answer
  /** If a person decides, it is what there was to decide on. */
  evidence: EvidenceRef[]
  /** What its agent asked Flab for, in order. */
  operations?: { at: string; operation: string; target?: string; refused?: string }[]
  /** The agent of the stage first, then those that it started and that those started. */
  agents?: Agent[]
}

/** Where automations are read, with those that are there. */
export interface AutomationSource {
  ref: Ref<'flab/automation'>
  title: string
  from: 'yours' | 'declared' | 'connection'
  state?: ConnectionAgents['state']
  /** Flab asks it right now. */
  asking?: boolean
  /** When it answered last. */
  at?: string
  wait_until?: string
  /** How many more there are than Flab holds. */
  more?: number
  problem?: string
  todo?: string
  notes?: string[]
  automations?: Automation[]
}

/** One thing that starts without the person. Nothing in it says more than its source does. */
export interface Automation {
  ref: Ref<'flab/automation'>
  id: string
  title: string
  /** Its page, where it can be changed. */
  url?: string
  /** The other side's own word for how it is. */
  word?: string
  /** What starts it, in a few words. */
  when?: string
  on?: boolean
  next?: string
  /** The zone of the clock that `when` is by, if it is one. */
  timezone?: string
  /** What the source says it covers, if that isn't a list of addresses. */
  covers?: string
  note?: string
  /** For how many days back the starts are. */
  days?: number
  /** How many starts there are besides these. */
  more?: number
  /** The addresses of its repositories, as far as the source says them. */
  repository?: string[]
  /** Of a declared one: its product, and how the names of its branches begin. */
  product?: string
  branches?: string
  /** The newest first. Missing if nobody can see them, as for a declared one. */
  starts?: AutomationStart[]
}

export interface AutomationStart {
  at: string
  /** Missing if it goes on, or if the source doesn't say what came of it. */
  outcome?: 'left' | 'nothing' | 'failed' | 'skipped'
  word?: string
  why?: string
  repository?: string
  url?: string
  /** Of the person's own: the conversation that it started. */
  conversation?: Ref
  left?: { url?: string; what?: 'pull_request' | 'comment' | 'review' | 'commit' }[]
}

/** A connection and the agents that are on the other side of it. */
export interface ConnectionAgents {
  ref: Ref<'flab/connection'>
  title: string
  /** Missing in the list of names. */
  agents?: AgentRow[]
  state?: 'broken' | 'asks' | 'asking' | 'ready' | 'failed'
  /** Flab asks it right now. */
  asking?: boolean
  /** When it answered last, which is when the agents were so. */
  at?: string
  /** It asked to be left alone until then, so nothing newer than `at` is read. */
  wait_until?: string
  /** How many days back what has ended is read, if it reads only so far. */
  back_days?: number
  /** How many more there are than Flab holds. */
  more?: number
  /** Why there is nothing newer, and what to do about it. */
  problem?: string
  todo?: string
  notes?: string[]
}

/**
 * One agent, a `flab/agent`, wherever it is. Whoever provides it fills in what it knows, and nothing
 * is guessed. The `agents` block shows a list of them as it is.
 */
export interface Agent {
  ref: Ref<'flab/agent'>
  /** The addresses of the repositories that it is in, such as `github.com/acme/shop`. */
  repository?: string[]
  /** The agent that started it. It can be one of another connection. */
  parent?: Ref<'flab/agent'>
  /** Its name inside of its conversation or visit, as entries and requests say it. */
  id: string
  /** A model wrote it, so it can say anything. */
  title?: string
  /** `done` says nothing about its work, and `unknown` that its end was never seen. */
  state:
    | 'queued'
    | 'starting'
    | 'working'
    | 'waiting'
    | 'asking'
    | 'done'
    | 'failed'
    | 'stopped'
    | 'unknown'
  started?: string
  ended?: string
  /** Its latest tool call, until it ends. */
  doing?: string
  /** What it asks for, in the engine's words. It is answered in Flab's own part of the page. */
  asks?: string
  /** How many agents it waits for. */
  waits_for?: number
  /**
   * When it ran (`there`), had a turn (`working`), waited for others and asked you, as far as that
   * was recorded. Without `to` it goes on. Missing if only `started` and `ended` are known.
   */
  spans?: {
    state: 'there' | 'working' | 'waiting' | 'asking'
    from: string
    to?: string
  }[]
  /** Why it failed or stopped. */
  why?: string
  /** With those of the agents that it started. Missing if the engine doesn't say, as the cost. */
  tokens?: { input: number; output: number; total: number }
  cost?: { amount: number; currency: string }
  /** The worker of a factory that it is, and the stage that it is in. */
  role?: string
  stage?: string
  /** Where it is. Missing for this computer. */
  place?: string
  /** The other side's own word for its state. */
  word?: string
  /** When Flab last heard of it. */
  seen?: string
  /** What can be done with it now, and why the rest can't. */
  /** Only of a conversation of this computer. */
  stop?: AgentStop
  can: AgentAbility[]
  cannot: Partial<Record<AgentAbility, string>>
}

export type AgentAbility = 'message' | 'answer' | 'stop' | 'wake'

/** A file that stays as it is, and why. */
export interface LeftFile {
  path: string
  why: string
}

/** The conversation that another one went on from. */
export interface AsideOf {
  /** Its id, on this computer. */
  conversation: string
  /** The message before which it left off. Missing if it went on from where that one was. */
  before?: string
  /** How many turns it has from there. */
  turns?: number
  /** The history and the files are there. */
  ready?: boolean
  failed?: string
  /** What its copy doesn't have as it was. */
  left?: LeftFile[]
}

/** One time that the person went back to before a message, or undid that. */
export interface WentBack {
  id: string
  before?: string
  /** The one that this undoes. */
  undoes?: string
  state: 'going' | 'done' | 'failed'
  failed?: string
  left?: LeftFile[]
  /** Files that had also changed outside of the turns. */
  also?: string[]
  undone?: boolean
  /** Until the next message. */
  can_undo?: boolean
}

/** A person asked to stop this one agent, and how far that is. */
export interface AgentStop {
  /** `stopped` only once its engine has said so. */
  state: 'stopping' | 'stopped' | 'ended' | 'refused' | 'no_answer' | 'lost'
  /** The engine's words, where it said no. */
  why?: string
}

/** A conversation with an engine, as in a list. */
export interface ConversationSummary {
  ref: Ref<'flab/conversation'>
  /** The one that it went on from. */
  aside_of?: AsideOf
  /** The addresses of the repositories that it is in, such as `github.com/acme/shop`. */
  repository?: string[]
  /** The one that the person gave, else the engine's, else the beginning of their first message. */
  title: string
  /** `asking`: an agent can't go on without an answer. Missing if its folder can't be read. */
  state?: 'asking' | 'working' | 'ready' | 'interrupted'
  product?: string
  /** The person's own folder, if it works in there and not in a copy. */
  folder?: string
  engine?: string
  model?: string
  /** The mode that the engine says it uses. */
  mode?: {
    /** The engine's own word for it. */
    mode: string
    name?: string
    /** What the engine says that it does, in one line. */
    description?: string
    /** How much it asks, if the engine says it in Flab's words. */
    asks?: string
    /** It uses an API key, so the person pays for what is used. */
    paid?: boolean
  }
  /** What the engine of its latest session said that it can do. Only for showing. */
  harness?: { operations?: Record<string, { state?: string; reason?: string }> }
  started?: string
  started_by?: Asker
  /** When something was last said or happened. */
  changed?: string
  /**
   * Since when it is in this state: the oldest open question, the start of the work, or else the
   * end of it. Missing if its folder can’t be read.
   */
  since?: string
  /** The first 300 characters of your last message. Only for Flab’s own tools, not in a search. */
  wanted?: string
  /**
   * The open question, or the end of the latest answer, in at most 1,000 characters. Missing while
   * it works. Only for Flab’s own tools, not in a search.
   */
  came?: string
  /**
   * The latest turn ended without an answer, and why. Not if you stopped it. A tool that isn’t
   * Flab’s own gets `yes`.
   */
  failed?: string
  /** A limit of the engine is why it failed, until this time if the engine named one. */
  limit?: { until?: string }
  /**
   * A message of yours waits and can’t be sent, and why. In a list and a query, a tool that isn’t
   * Flab’s own gets `yes`.
   */
  held?: string
  /**
   * How far the record was when something last came for you. It only grows: what has a larger one
   * than you dealt with is new.
   */
  mark: number
  /** When the latest turn ended with an answer. */
  answered?: string
  /** How many files that turn edited, as far as its engine showed it. */
  files?: number
  turns: number
  /** Whether its engine is there or about to be. */
  runner: boolean
  /** It works in a private copy that is still there. */
  copy?: boolean
  /** The person asked to remove its copy or all of it. Nothing more can be said. */
  closing?: 'remove_copy' | 'delete'
  /** What it takes on the disk, in bytes, where a list asked for it. */
  size?: number
  usage: {
    tokens: { input: number; output: number; total: number } | null
    cost: { amount: number; currency: string } | null
    /** Agents that it started whose tokens aren't in there. */
    without_agents: number
    /**
     * How many tokens of the main agent's context are used, and how many there is room for, as the
     * engine said it last. During a turn, and after one that was cut off, failed or brought no new
     * number, that can be from before it. Missing if nobody knows, and always for a tool that isn't
     * Flab's own.
     */
    context?: {
      used: number
      size: number
      /** The engine may have made the size up, so nothing should be warned from it. */
      size_unsure?: true
      /** It is from before the latest turn: the engine said nothing new since. */
      earlier?: true
    }
  }
  /** The addresses of the tickets that a person sent to it on a card. */
  works_on?: string[]
  /** The work item that the person said it works on. */
  work?: Ref<'flab/work'>
  /** It is to make a tool, or to change the one in this folder. It allows nothing. */
  makes?: { tool?: string }
  /** The workspace that it makes or changes. `turn` goes up with every step of it. */
  workspace?: {
    /** Nothing for a new one until it is kept. */
    name: string | null
    turn: number
    set_by: 'agent' | 'person'
    /** The turn that was kept. If it is `turn`, nothing is new since. */
    kept?: number
  }
  /** The tools that its agent made. Only the person keeps one, in Flab’s own part of the page. */
  tools?: {
    /** Of its folder. */
    name: string
    title: string
    /** Goes up each time that the agent shows it. */
    revision: number
    /** The person had none of this name. */
    new?: boolean
    at: string
    /** What the person decided about this revision. */
    decided?: 'kept' | 'put_away'
    /** The commit that kept it. Missing if it was kept with a workspace. */
    commit?: string
  }[]
  /** What is wrong with its folder. */
  problems: string[]
}

/**
 * Everything about a conversation but what was said and done: see `view.entries`. If its folder
 * can't be read, only what is in the summary is there. A tool that isn't Flab's own gets only some
 * of these fields, and of some only a part: `docs/extensions.md` lists what it gets, and a new one
 * isn't given until it is named there.
 */
export interface Conversation extends ConversationSummary, Partial<ConversationDetails> {}

/**
 * What a turn changed in the files, or the whole conversation. A change that isn't kept has no files
 * and says why in `missing`.
 */
export interface Changes {
  files: ChangedFile[]
  /** How many more there are, if Flab lists not all. */
  more_files: number
  /** Whether the patch ends before the change does. */
  cut?: boolean
  /** What the folder has that Flab leaves out, such as large files. */
  left_out?: { path: string }[]
  /** Why Flab can't tell, such as `the turn isn't over`. */
  missing?: string
  /** What one has to know to read it right, in Flab's words. */
  notes?: string[]
  /** The change as Git writes it. It can be large, and `view.read` gives it in parts. */
  patch?: Ref<'flab/evidence'>
  /**
   * All lines that a changed file has after the change, by its path. `view.read` gives them in parts,
   * as `text`. Only for a file of this change, and not for a very large one.
   */
  whole?: Record<string, Ref<'flab/evidence'>>
  /** Only for a whole conversation: its latest turn has no end yet, so its change isn't in it. */
  behind?: boolean
}

export interface ChangedFile {
  path: string
  change: 'added' | 'changed' | 'removed'
  added?: number
  removed?: number
  /** Each of these has no lines in the patch. */
  binary?: boolean
  /** Its content wasn't kept, such as of a large file. */
  not_shown?: boolean
  /** A content of it was kept once, and isn't there any more. */
  gone?: boolean
  /** It changed also while no turn ran. */
  between_turns?: boolean
}

/** What goes along with a message, as the person saw it. */
export interface Card {
  about?: Ref
  /** The address of the thing, if it has one that tells it apart. */
  url?: string
  title: string
  /** What the engine gets with the message. */
  text: string
  /** All of it, if `text` is only its beginning and its end. The engine can ask for it. */
  whole?: string
  /** How many bytes of the thing are in neither, because it is too long. */
  lost?: number
  /** What the person says about it. It is a part of their message. */
  comment?: string
}

/** What the person wrote on something in a tool, and hasn't sent yet. */
export interface WaitingComment {
  /** The one that the tool gave it. */
  key: string
  comment: string
}

/** A picture that a person sent with a message. `view.picture` gives it to Flab's own tool, and those
 * of pages that the agent looked at. */
export interface Picture {
  id: string
  mime: string
  bytes: number
  width: number
  height: number
  /** Of the file. Whoever made the file chose it. Missing if it had none that can be shown. */
  name?: string
}

/**
 * A message of the person that is on its way to Flab, from the field below your tool. It isn't sent
 * yet, and can still come back into the field. Show it pale, where it will stand.
 */
export interface Sending {
  /** `null` for the first one of a conversation that doesn't exist yet. */
  conversation: string | null
  /** When they sent it. */
  at: string
  text: string
  /** What goes with it. */
  along?: { title: string; comment?: string }[]
  /** Only Flab's own tool gets them. `small` is a small one of it, as a `data:` address. */
  pictures?: (Picture & { small?: string })[]
}

/** One task of the list that an agent keeps, in its words. */
export interface Task {
  text: string
  /**
   * `pending`, `in_progress`, `completed`, `cancelled`, or what else the engine calls it. Empty if it
   * says nothing.
   */
  status: string
}

export interface ConversationDetails {
  /** Each time that the person went back or undid that, in order. */
  backs?: WentBack[]
  /** What going back and going on in a second one didn't do, if one of them happened. */
  limits?: string[]
  /** The work that its agents started at a service, as far as its record has it. */
  started_elsewhere?: { agent: string; server: string; task?: string }[]
  /** Why it was interrupted. */
  reason: string
  /** The latest turn. 0 before the first. */
  turn: number
  /**
   * The model that was chosen for it, from the next message on. `model` is the one that the engine
   * says it uses, which can still be the one before.
   */
  chosen_model?: string
  /** How much effort that model takes, as the engine calls the level. Nothing if it has no levels. */
  effort?: string
  /** The level that was chosen for it, from the next message on. */
  chosen_effort?: string
  /** The mode that was chosen for it, if its engine only gets it with the next message. */
  chosen_mode?: string
  /** What the person read about its mode before the first message, if they chose none. */
  shown_mode?:
    | { type: 'unknown' }
    | { type: 'none' }
    | { type: 'mode'; mode: string; asks?: string; words: string }
  /**
   * The mode that its latest session was opened with, and what it can be changed to. `modes` is only
   * for Flab's own tools.
   */
  opened?: {
    at: string
    mode: string
    modes?: { mode: string; name?: string; description?: string }[]
  }
  /**
   * The messages that weren't sent yet. They become entries when they are. Their cards by name only:
   * who takes a message back gets all of them. `text` and `along` are only for Flab's own tools.
   */
  waiting: {
    id: string
    at: string
    by?: Asker
    text?: string
    along?: Pick<Card, 'about' | 'title' | 'comment'>[]
    pictures?: Picture[]
    /** It is to go into the turn that works. */
    add?: boolean
    /** Why it waits although it is to be added. Without this, it goes in soon. */
    why?: string
  }[]
  /**
   * What an agent asks for. Only the person can answer, in Flab's own part of the page. A tool that
   * isn't Flab's own gets `id`, `at`, `agent` and `kind`, and what it says from `view.entries`.
   */
  open: OpenRequest[]
  /** What it may do again without asking. */
  allowed: {
    answer: string
    at: string
    covers: Covers
    allows?: Allows
    request: unknown
    uses: number
  }[]
  /** `taken`, `included` and `changed` name files, and are only for Flab's own tools. */
  place:
    | { type: 'copy'; repository: string; commit: string; taken?: string[]; included?: string[] }
    /** `flab`: it is the person's Flab repository, in a conversation without a product. */
    | { type: 'folder'; path: string; commit?: string; changed?: string[]; flab?: boolean }
    | { type: 'empty' }
  /** What runs although no turn is open: a turn that the engine began, or commands. */
  runs_on?: { by_itself: boolean; commands: string[]; since?: string }
  /** What a message can begin with after a `/`, as its engine last listed it. */
  commands?: string[]
  /** What they do, by name, in the words of the engine or of the repository. Not each one says it. */
  command_descriptions?: Record<string, string>
  /**
   * The main agent’s list of tasks, the latest one. Missing while there is none. `left_out` counts
   * those of it that aren’t in `entries`. Only for Flab’s own tools.
   */
  tasks?: { entries: Task[]; left_out?: number }
  /** Working copies that the engine made beside Flab’s own, and a command that brings their commits. */
  elsewhere?: { folder: string; get?: string }[]
  /** Since when the private copy is gone. What couldn't be removed is in `left`. */
  copy_removed?: {
    at: string
    files: number | null
    left?: { path: string; why: string }[]
    /** Its changes are safe in the patch, and its files aren't all gone yet. */
    unfinished?: boolean
  }
  /** The changes that the copy had, as a patch. */
  kept_diff?: Ref<'flab/evidence'>
  /**
   * The private copy isn't prepared, and no agent begins in it before a person says how to go on.
   * `command` is the one that failed, with the end of what it printed, and `commands` what another
   * try would run.
   */
  unprepared?: { command?: string; reason: string; output?: string; commands?: string[] }
  /** Made out of the copy, when somebody asked for it. */
  branches: { id: string; name?: string; commit?: string; failed?: string }[]
  /** Messages that may have arrived. Nobody knows. */
  unsure: string[]
  /** How many lines of what was said can't be read. */
  unread?: number
  /** The main one first, with the id `main`. */
  agents: Agent[]
  /** Why the engine couldn't load it again, the last time. */
  lost: string
  /** Only for one that goes on elsewhere, on a service that a connection talks to. */
  there?: There
}

/** One that a cancel would end. */
export interface ThereOpen {
  id: string
  title?: string
  role?: string
  state?: Agent['state']
  word?: string
}

export type ThereChange = 'answer' | 'reply' | 'wake' | 'cancel'

/** One press of a button of Flab's for it, and how it ended. */
export interface Pressed {
  key: string
  change: ThereChange
  at: string
  times: number
  text?: string
  question?: string
  /** What the question said when it was answered. */
  question_text?: string
  open?: string[]
  on_its_way?: true
  result?: 'done' | 'refused' | 'failed' | 'unknown'
  reason?: string
  when?: 'now' | 'next'
  can_repeat?: boolean
}

/**
 * Where it goes on, and what a person has to see before they press anything. All texts come from
 * strangers.
 */
export interface There {
  connection: string
  /** What the person called the connection. */
  service: string
  server: string
  /** The connection's name, if another one is like it. */
  name?: string
  /** Only a `foreman` can be written to. */
  what?: 'foreman' | 'worker' | 'task'
  state?: Agent['state']
  /** The service's own word for it. */
  word?: string
  title?: string
  /** Where the work is, such as a repository. */
  container?: string
  url?: string
  since?: string
  why?: string
  /** Why it waits although nothing is wrong. */
  hold?: string
  seconds?: number
  /** The `id` of the one that this works for. */
  parent?: string
  question?: {
    id: string
    text: string
    options?: string[]
    about?: { title?: string; text?: string }
    /** The text is only its beginning, so nobody answers it from here. */
    cut?: true
    /** How many suggested answers aren't among `options`, because there are too many or they are too long. */
    left_out?: number
  } | null
  open?: ThereOpen[]
  /** What a cancel ends besides, and isn't an agent. */
  also?: ThereOpen[]
  can?: ThereChange[]
  cannot?: Partial<Record<ThereChange, string>>
  /** The service asked to be left alone until then, so nothing newer than `seen` is read. */
  wait_until?: string
  /** Why the token can't change anything. */
  token?: string
  /** When the last look went well. */
  seen: string | null
  /** Why there is nothing newer. */
  problem: { problem: string; todo: string } | null
  notes: string[]
  presses: Pressed[]
}

/**
 * What "Allow in this conversation" allows: this command, reading or changing these files, or only
 * exactly the same again. The others are wider: commands that begin like this one, reading or changing
 * files in the folder of the conversation, or one server. {@link Allows} has it in words.
 */
export type Covers =
  'command' | 'read' | 'change' | 'exactly' | 'commands' | 'reads' | 'changes' | 'server'

/** What a lasting answer covers: in a few words, such as `cargo test`, and as the exact rule. */
export interface Allows {
  short: string
  rule: string
}

/** A file or a folder that a request names. The runner looked where it is when the request came. */
export interface Named {
  /** As the engine wrote it. */
  path: string
  /** From the folder of the conversation on, and empty for that folder. Only if it surely is there. */
  short?: string
  /** It is outside of that folder, or leads out of it. */
  outside?: boolean
  /** Where it really is, if that isn't what its text says. */
  leads_to?: string
  /** Nobody can say where it leads. */
  unsure?: boolean
}

/** What there is to know about a request beside its text, only for showing it. */
export interface Shows {
  files?: Named[]
  /** Where a command runs, if the engine says it. */
  folder?: Named
  /** What the settings of the tool mean, as sentences. */
  notes?: string[]
  /** The fields of the input that say nothing beyond all this. */
  said?: string[]
}

export interface OpenRequest {
  id: string
  at: string
  /** Who asks. */
  agent: string
  kind: 'permission' | 'form'
  /** As the engine sent it. */
  request?: unknown
  answers?: ('once' | 'conversation' | 'no')[]
  /** Missing if it can't be allowed for the conversation. */
  covers?: Covers
  /** What it would cover then. */
  allows?: Allows
  /** Missing from a runner from before that wrote it down. */
  shows?: Shows
  /** A form with a field that Flab doesn't know. */
  only_skip?: boolean
}

/**
 * One thing that somebody said or did in a conversation. All texts come from a person, a model or a
 * program, so show them as text and never as HTML.
 */
export type Entry = {
  /** Its place in the conversation, from 1. It never changes. */
  n: number
  at: string
  /** Whose it is. The main one is `main`. */
  agent: string
} & (
  | {
      type: 'message'
      id: string
      turn: number
      /** When the person wrote it. `at` is when it was sent. */
      said?: string
      by?: Asker
      text: string
      /**
       * How long its turn took. Not there while the turn goes on, and never elsewhere or in one that
       * was added to a turn.
       */
      seconds?: number
      /** Somebody added it to a turn that worked, and this is what became of it. */
      added?: 'added' | 'read' | 'next' | 'taken_back' | 'kept' | 'unsure'
      along?: {
        title: string
        about: Ref | null
        /** What it is, word for word. */
        evidence: Ref<'flab/evidence'>
        /** What the person says about it. */
        comment?: string
      }[]
      pictures?: Picture[]
      /**
       * Only elsewhere: the service lists no turn of it yet, or nobody knows whether it arrived.
       */
      mark?: 'sending' | 'next_turn' | 'unknown'
    }
  /** What the service says about some work. Never a passed check. */
  | {
      type: 'report'
      what: 'pull_request' | 'result' | 'error'
      title?: string
      text?: string
      url?: string
      state?: string
      /** What the person calls the service that says it. */
      by: string
    }
  /** `cut`: it was very long, and the rest isn't here. */
  | { type: 'answer' | 'thought'; text: string; cut?: true }
  | {
      type: 'tool'
      title: string
      /** The command that it ran, word for word. The title can be the engine's words for it. */
      command?: string
      /** The file that it is about, from the folder in which the conversation works. */
      path?: string
      /** It is one of Flab’s own operations, such as `show_tool`. `sayOperation` has the words for it. */
      operation?: string
      /** What that operation is about, in the agent’s words, such as the folder of a tool. */
      about?: string
      /** In ACP's words, such as `execute` or `edit`. */
      kind?: string
      /** In ACP's words. `unknown` if its end was never seen. */
      /** `stopped`: it had no end when somebody stopped the turn, and `unknown`: nobody saw its end. */
      state: 'pending' | 'in_progress' | 'completed' | 'failed' | 'stopped' | 'unknown'
      exit?: number
      seconds?: number
      /** The end of what it printed. */
      output?: string
      /** All of it, if `output` isn't. */
      all_output?: Ref<'flab/evidence'>
      /** How long all of it is, for an operation of Flab. */
      bytes?: number
      /** What it took a picture of, for `look_at_page`. Its name is the address. */
      picture?: Pick<Picture, 'id' | 'width' | 'height' | 'name'>
      changes?: FileChange[]
    }
  | {
      type: 'permission'
      id: string
      title: string
      command?: string
      kind?: string
      state: 'open' | 'allowed' | 'refused' | 'cancelled' | 'lost'
      changes?: FileChange[]
      by?: Asker
      /** Nobody was asked, because it was allowed for the whole conversation before. */
      remembered?: true
    }
  | {
      type: 'form'
      id: string
      title: string
      questions?: FormQuestion[]
      state: 'open' | 'answered' | 'skipped' | 'cancelled' | 'lost'
      by?: Asker
      values?: Record<string, unknown> | null
    }
  /** Another agent began. `id` is the one to ask for its entries. */
  | { type: 'agent'; id: string; title?: string; state: Agent['state']; seconds?: number }
  /** From Flab. */
  | {
      type: 'note'
      what:
        | 'turn_failed'
        | 'interrupted'
        | 'stopped'
        | 'session_lost'
        | 'no_tools'
        | 'model'
        | 'branch'
        | 'branch_failed'
        /** The engine shortened what it remembers. */
        | 'summary'
        /** The turn ran into a limit of the engine. */
        | 'limit'
        /** A person chose to go on without the commands that prepare the private copy. */
        | 'unprepared'
        /** Only elsewhere: what it was given to do. */
        | 'task'
        /** The entries from `since` on are left behind: the engine doesn't know them any more. */
        | 'went_back'
        /** The entries from `since` on count again. `undoes` is the id of that going back. */
        | 'undone'
        | 'back_failed'
        /** The history and the files of the conversation that it went on from are there. */
        | 'aside'
        | 'aside_failed'
      text?: string
      /** The id of one in `backs`. */
      back?: string
      undoes?: string
      /** The number of an entry. */
      since?: number
      /** How many files couldn't be put back. */
      files_left?: number
      by?: Asker
      /** When the limit counts until, if the engine named a time. */
      until?: string
    }
)

/** What a form asked. Its answer is in the `values` of the form, under `name`. */
export interface FormQuestion {
  name: string
  question: string
  /** The value with the answer in the person’s own words, for a question with choices. */
  own?: string
  /** What a choice was called, if that isn’t its value. */
  choices?: { value: string; title: string }[]
}

export interface FileChange {
  path: string
  /** The file wasn't there before, as far as the engine says it. */
  new?: true
  added: number
  removed: number
  evidence: Ref<'flab/evidence'>
}

/** Some entries of a conversation, in their order. */
export interface Entries {
  entries: Entry[]
  /** There are older ones. */
  more: boolean
  /** How far the conversation went. `view.follow` goes on from here. */
  end: string
}

/**
 * Something new in a conversation: text at the end of an entry, or an entry with all that it says
 * now. It takes the place of the one with the same number, if there is one.
 */
export type EntryPart = { entry: number; add: string } | Entry

/** `null` means the engine didn't report it. That is not the same as zero. */
export interface Usage {
  tokens: { input: number; output: number; total?: number } | null
  cost: { amount: number; currency: string } | null
  /** More was used: a turn goes on or was cut short, or its agent started others. */
  incomplete: boolean
  /** Time spent working. Waiting for a person doesn't count. */
  seconds: number
}

type Check = {
  type: 'check'
  name: string
  status: 'passed' | 'failed' | 'unknown'
  seconds?: number
}

/** A reference to evidence, with what it is about. */
export type EvidenceRef = Ref<'flab/evidence'> &
  ({ type: 'diff' } | Check | { type: 'log'; name: string })

/** A part of some evidence. Its text is only that part. Sizes are in bytes. */
export type Evidence = (
  | { type: 'diff'; patch: string }
  | (Check & { log: string })
  | { type: 'log'; name: string; text: string }
) & {
  /** Of the whole. */
  size: number
  /** Where this part starts. */
  offset: number
  /** Where the next part starts. Missing if this is the end. */
  next?: number
}

/**
 * Who asked for something, as far as Flab can tell from the way they came in. A `tool` is only what
 * the page said.
 */
export type Asker = { through?: 'page' | 'command' | 'api' | 'mcp' } & (
  | { who: 'person' | 'account' | 'flab' }
  | { who: 'tool'; claimed_name: string }
  | { who: 'agent'; run: string; stage: string; visit: number; attempt: number }
  /** An agent that you talk to, which works on a goal. */
  | { who: 'agent'; conversation: string; run?: never; stage?: never }
)

/** The notes of a goal. Anybody who writes on it may have written them, so show them as text. */
export interface Notes {
  text: string
  /** How often they were changed. A line that can't be read counts, so versions can skip numbers. */
  revision: number
  /** The last change. Missing if there was none. */
  changed?: string
  changed_by?: Asker
  /** Conversations on this goal may change them and add items below it. Missing if they may not. */
  allowed?: { at: string; by?: Asker }
  /** The last 20 before `before`, the newest first. */
  versions?: { revision: number; at: string; by?: Asker; text: string }[]
  /** There are older ones than those. */
  more?: boolean
  problems: string[]
}

/** A factory in the Flab repository, as in a list. */
export interface FactorySummary {
  ref: Ref<'flab/factory'>
  name: string
  /** The latest commit, if that has it. Only then can a run use it, as `name@commit`. */
  commit?: string
  stages: number
  /** How many mistakes its files have, as `flab check` says them. */
  problems: number
  /** Something in its folder isn't committed. */
  changed: boolean
  /** Somebody is changing it. */
  draft: boolean
}

/** A factory with its `factory.yaml`, and what somebody is typing. */
export interface Factory {
  ref: Ref<'flab/factory'>
  name: string
  commit?: string
  /** Where it is in the Flab repository. */
  file: string
  /** Missing if the file can't be shown. `problems` says why. */
  text: string | null
  /** Stands for this text. A draft that starts from it has this as its `base`. */
  base: string | null
  /** The file isn't committed like this. */
  changed: boolean
  /** Of the file. */
  plan: Plan
  problems: FactoryProblem[]
  /** By name. Those with mistakes aren't here. */
  workers: Record<string, { engine: string; model?: string; mode?: string }>
  /** Goes up with each change of the draft. See `flab/factory.draft`. */
  revision: number
  draft: FactoryDraft | null
  /** The draft can't be read. Throw it away with `flab/factory.draft` without a `text`. */
  damaged?: boolean
}

export interface FactoryDraft {
  text: string
  /** Stands for the file that it started from. If it isn't the `base` of the factory, both changed. */
  base: string | null
  plan: Plan
  problems: FactoryProblem[]
}

export interface FactoryProblem {
  file: string
  line: number | null
  message: string
  fix: string
}

/**
 * The plan of a factory: what a drawing of it needs. It is as much as can be read, also of a file
 * with mistakes. All texts in it were written by somebody, so show them as text.
 */
export interface Plan {
  /** The name of the first stage. */
  start?: string
  /** In the order they are written. */
  stages: PlanStage[]
  limits: RunLimits
  /** Whether the text could be read to its end. */
  complete: boolean
}

export interface PlanStage {
  name: string
  /** The lines of the text that it is written in, counted from 1. */
  from: number
  to: number
  does?: 'work' | 'check' | 'command' | 'ask' | 'foreman'
  /** Who works in it. A foreman is the first one. */
  roles: string[]
  command?: string
  /** What a person is asked. */
  question?: string
  /** The checks that decide the outcome. */
  gates: string[]
  /** How often it may run. */
  visits: number
  /** `to` is a stage, `done`, `stopped`, or a name that nothing has. */
  next: { on: string; to: string; line: number }[]
}

/** What a run may use before Flab pauses it and asks. What is missing has no limit. */
export interface RunLimits {
  cost?: { amount: number; currency: string }
  tokens?: number
  /** Time spent working. */
  seconds?: number
  /** How often each stage may run. */
  visits: number
}

/** What a run may use in all, with what `continue` allowed. */
export interface RunAllowed {
  cost?: { amount: number; currency: string }
  tokens?: number
  seconds?: number
  /** For each stage. */
  visits: Record<string, number>
  /** A person accepted that its spending can't be measured. */
  unmeasured: boolean
}
