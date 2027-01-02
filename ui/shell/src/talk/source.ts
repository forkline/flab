/**
 * What a person does in a conversation. Only Flab's own part of the page calls this, and a tool has no
 * way to it. See `docs/decisions/0057-the-field-is-flabs.md`.
 */
import type {
  Card,
  Conversation,
  ConversationSummary,
  Picture,
  Ref,
  There,
  ThereChange,
} from '@forkline/flab-tool'
import type { PictureData } from '@forkline/flab-tool/protocol'
import {
  type DraftWorkspace,
  type GitLook,
  type GitStep,
  type KeptWorkspace,
  type NewNotes,
  type PullRequestChecks,
  Refusal,
} from '../api.ts'
import { readEvents } from '../events.ts'

export type { Card, Picture }

/** A card for each thing that there is one for. */
export type Carded =
  | { result: 'done'; cards: Card[]; left_out: { ref?: Ref; reason: string }[] }
  | { result: 'refused' | 'unknown'; reason?: string | undefined }

/** Where a conversation about a product could work, or in your Flab repository. See the core. */
export interface Where {
  /** The names of all repositories of the product. */
  repositories: string[]
  /** The one that the rest is about. */
  repository: string
  folder: string
  commit?: string
  /** Missing if the checkout is on none. */
  branch?: string
  changed: ChangedFile[]
  /** The ignored files that go along. */
  included: { path: string; size?: number }[]
  /** Why there can't be a private copy. */
  no_copy?: string
  /** The conversations that work in the folder itself. */
  in_folder: ConversationSummary[]
  /** One entry for each harness that would start or use something from it without asking. */
  starts?: RepositoryStarts[]
  /** How the latest new session of each engine began here, by the name of the engine. */
  begins?: Record<string, { copy?: Begins; folder?: Begins }>
  /** Those that a private copy can start from. A `remote` one is only there, as last fetched. */
  branches?: { name: string; commit: string; remote?: boolean }[]
  /** What the product names to prepare a private copy. */
  prepare?: Preparing
}

/** Commands that run in a new private copy, once a person has allowed them as they are. */
export interface Preparing {
  /** The repository of the product that this is about. */
  repository: string
  commands: string[]
  /** How long each may take. */
  timeout_seconds: number
  /** Stands for all of this. Allowing names it. */
  content: string
  allowed: boolean
  /** What was allowed there before, if it was something else. */
  before?: { commands: string[]; timeout_seconds: number }
}

/** What became of the choice how to go on with a copy that isn't prepared. */
export type Chosen = { result: 'goes' } | { result: 'asks'; prepare: Preparing }

export interface RepositoryStarts {
  /** As the `kind` of an engine. */
  kind: string
  /** The harness, as people know it. */
  name: string
  starts: RepositoryStart[]
}

export interface RepositoryStart {
  file: string
  /** `unknown` is a file of which Flab can’t say all that is in it. */
  kind: 'hook' | 'server' | 'helper' | 'variable' | 'plugin' | 'unknown'
  name?: string
  /** The command or the address. */
  runs?: string
}

export interface ChangedFile {
  path: string
  change: string
  /** In bytes. Missing if it's gone. */
  size?: number
  /** Why it can't go along. */
  stays?: string
}

/**
 * `seen` is the folder that the page shows. Flab only compares it, and begins nothing if its settings
 * name another one now.
 */
/** The folder of a conversation, or that of a product for a new one. Without any, your Flab repository. */
export type FilesIn = { conversation: string } | { product: string; repository: string } | object

export interface FoundFiles {
  /** Their paths from the folder, the best ones first. */
  files: string[]
  /** Others fit too. */
  more: boolean
}

export type NewPlace =
  | {
      type: 'copy'
      repository: string
      commit: string | undefined
      taken: string[]
      included: string[]
      seen: string
      /** Without the commands that the product names to prepare it. */
      unprepared?: boolean
    }
  | { type: 'folder'; repository: string; seen: string }
  /** Your Flab repository itself. Which folder that is, only Flab says. */
  | { type: 'flab'; seen: string }
  | { type: 'empty' }

export interface NewTalk {
  text: string
  along?: Card[] | undefined
  /** The ids of those that Flab has already. */
  pictures?: string[] | undefined
  product?: string | undefined
  place: NewPlace
  engine?: string | undefined
  /** As the engine calls it. By default, the usual one of the engine. */
  model?: string | undefined
  /** How much effort it takes, as the engine calls the level. Without one, the engine picks. */
  effort?: string | undefined
  /** As the engine calls it. By default, the one of the engine's own settings. */
  mode?: string | undefined
  /** What the field said about it, if the person chose none. The message waits if that was wrong. */
  shown_mode?: ShownMode | undefined
  /** By default the first words of the message. */
  title?: string | undefined
  /** The same one for the same wish, so that asking again can't start a second one. */
  key: string
  /** The id of the work item that it works on, which the person sees before they send. */
  works_on?: string | undefined
  /** It is to make a tool, or to change the one in this folder. It allows nothing. */
  makes?: { tool?: string } | undefined
  /** The one that the agent changes as a draft. */
  workspace?: { name: string } | undefined
}

/** What a private copy holds, for a branch or a run. */
export interface CopyLook {
  repository: string
  /** The commit that it was made from. */
  start: string
  /** Says what all its files hold now. */
  tree: string
  files: { path: string; change: 'added' | 'changed' | 'removed'; yours: boolean }[]
  /** How many more there are. */
  more_files: number
  /** All of those that the person took along, also the ones that `files` doesn’t name. */
  taken: string[]
  diff: string
  cut: boolean
  /** What no branch gets. */
  ignored: string[]
  more_ignored: number
  /** Why no branch can be made as the copy is. */
  uncommitted?: string
}

/** What “Next step” begins with. */
export interface NextLook {
  title: string
  /** Your first message and the engine’s last answer. */
  text: string
  /** The engine’s last answer alone. */
  answer: string
  copy: CopyLook | null
  /** Working copies that the engine made beside it, which the branch doesn’t have. */
  elsewhere?: { folder: string; get?: string }[]
  /** Why nothing can be made out of the copy right now. */
  busy?: string
  /** Why Flab can’t take anything out of the copy, such as a repository inside it. */
  copy_problem?: string
}

/** How much a private copy holds that no branch has, as Flab counts it when it’s asked. */
export interface InCopy {
  /** Those that a branch made now would have. */
  files: number
  added: number
  removed: number
  /** A branch that was made from the copy is in the repository, with less than this. */
  partly?: boolean
  /** Why no branch can be made of the copy as it is. */
  blocked?: string
  /** Why it isn’t known whether a branch has it. */
  unsure?: string
  /** The engine works, so nothing was counted. */
  works?: boolean
  /** Why it isn’t known, which is never the same as nothing. */
  problem?: string
}

export type Wrote = 'flab' | 'engine' | 'person'

export interface NewNext {
  make: 'work' | 'run' | 'branch'
  title: string
  text: string
  wrote: Wrote
  product?: string | undefined
  factory?: string | undefined
  from?: { type: 'commit'; commit: string } | { type: 'copy'; tree: string } | undefined
  /** For a run. */
  notes?: NewNotes
  /** The same one for the same wish. */
  key: string
}

export interface Made {
  work?: Ref
  run?: Ref
  branch?: { name: string; commit: string }
}

export type Summary =
  | { state: 'waiting' | 'working' }
  | { state: 'done'; text: string }
  | { state: 'failed'; reason: string }

/** As `Talked`, for what isn’t a conversation. */
export type Outcome<T> =
  | { result: 'done'; value: T }
  | { result: 'refused'; reason: string }
  | { result: 'unknown'; reason?: string | undefined }

export type Answer =
  | { answer: 'once' | 'conversation' }
  | { answer: 'no'; message?: string }
  /** Of a form. `null` skips it. */
  | { values: Record<string, unknown> | null }

export interface TakenBack {
  id: string
  text: string
  along?: Card[]
  pictures?: Picture[]
}

export type AddedPicture =
  | { result: 'done'; picture: Picture }
  | {
      result: 'refused' | 'unknown'
      reason?: string | undefined
      /** The same one could be taken later. */
      again: boolean
    }

/**
 * - `refused`: nothing happened, and `reason` says why. With a `conversation`, the message had arrived
 *   there, and was sent again with other choices.
 * - `unknown`: nobody can tell. Asking again with the same `key` is safe.
 */
export type Talked =
  | { result: 'done'; conversation: Conversation; taken_back?: TakenBack[] }
  | { result: 'refused'; reason: string; conversation?: string | undefined }
  | { result: 'unknown'; reason?: string | undefined }

/** A conversation with the places where the words are. Every `text` in it is data. */
export interface FoundIn extends ConversationSummary {
  /** The title, if it has the words, and then the last places. */
  hits: {
    kind: 'title' | 'message' | 'answer'
    /** The entry to show. Missing for the title. */
    entry?: number
    /** An agent below the main one wrote it. */
    below?: boolean
    /** The title that the map of agents has for it. */
    by?: string
    text: { text: string; found?: boolean }[]
  }[]
  more_hits: boolean
}

export interface Found {
  conversations: FoundIn[]
  more: boolean
}

/** What would be lost for good. See `Loses` in the core. */
export interface Loses {
  title: string
  size: number
  messages: number
  answers: number
  /** In the folder that the conversation has of its own. */
  own_files?: string[]
  more_own_files?: number
  own_unsure?: string
  /** What Flab didn't put into the conversation's folder. */
  others?: string[]
  more_others?: number
  copy?: {
    files: { path: string; change: 'added' | 'changed' | 'removed'; private?: boolean }[]
    more_files: number
    ignored: string[]
    more_ignored: number
    problem?: string
    /** What no patch of the files has. */
    repositories: string[]
    more_repositories: number
    stashes: string[]
    more_stashes: number
    commits: string[]
    more_commits: number
    staged: string[]
    more_staged: number
    /** Not committed in other working copies of the private repository. */
    worktrees: string[]
    more_worktrees: number
    tags: string[]
    more_tags: number
    unsure: string | null
  }
  work: number
  runs: number
  branches: string[]
}

export interface Removal {
  done: boolean
  /** Send this back to do it. */
  sure?: string
  loses?: Loses
  changed?: boolean
  engine_kept?: string
  engine_unknown?: boolean
  left?: Left[]
  going_on?: boolean
}

/** Something that couldn't be removed. */
export interface Left {
  path: string
  why: string
}

export interface LeftOver {
  /** Of the conversation. */
  id: string
  folder: string
  left: Left[]
}

export type How = 'delete' | 'remove-copy'

/** How much an engine does without a question, as it calls it. */
export type Mode = NonNullable<Conversation['mode']>

/** What the person reads about the mode in which a conversation will begin. */
export type ShownMode = NonNullable<Conversation['shown_mode']>

/** How a new session began, before anybody chose a mode. */
export interface Begins {
  /** Missing if the engine has no modes. */
  mode?: Mode
  /** Those to choose from. */
  modes?: Mode[]
  /** What the latest conversation there that the person began had instead. */
  for_person?: ForPerson
}

/** The modes of a conversation that the person begins in the field. */
export interface ForPerson {
  /** The one in which it begins if the person chose none so far. Missing if the engine has none. */
  mode?: Mode
  modes?: Mode[]
}

export interface Engines {
  engines: string[]
  /** What a new conversation begins with: of the settings, or else of the one that was begun last. */
  default: string
  /** Missing for the usual one of that engine. */
  model?: string
  effort?: string
  about?: Record<string, EngineAbout>
}

export interface EngineAbout {
  /** As people know it. */
  title: string
  /** The harness that the command starts. Missing if Flab doesn't know it. */
  kind?: string
  /** Whether Flab can look for what a repository starts by itself with it. */
  looks_in_repository: boolean
  /** The mode that it had when it last opened a session on this computer. */
  last_mode?: Conversation['mode']
  /** What could be chosen then. */
  modes?: Mode[]
  /** The mode in which it begins by its own settings. Missing if Flab never heard it. */
  begins?: { last: Begins; empty?: Begins }
  /** The mode that the person chose last in a conversation with it, for the next one. */
  chosen_mode?: string
  /** They may have chosen one, and Flab doesn’t know which. Then it begins in the engine’s own. */
  choice_lost?: boolean
  /** What a conversation that the person begins has before Flab ever heard the engine. */
  at_first?: ForPerson
  /** The program that it needs, if that isn't on the computer of Flab. */
  missing?: string
  harness?: Described
}

/** What an engine says of itself, so it is only for showing. Nothing may depend on it. */
export interface Described {
  /** By its name, which can be one that this page doesn't know. */
  operations?: Record<string, { state?: string; reason?: string }>
}

/** An installed engine, as it answers for itself. */
export interface EngineCheck {
  /** As people know it. */
  name: string
  /** The program in which a person signs in. */
  sign_in_with: string
  version: string | null
  /** `state` is `tried`, `other` or `unknown`, and a newer Flab can know more. */
  tried: { state: string; versions: string[] }
  signed_in: boolean | null
  /** When that was so, if Flab found it out earlier and not for this answer. */
  signed_in_at?: string
}

/** The editors of the person that Flab may start. See `docs/decisions/0109-open-in-your-editor.md`. */
export interface EditorsHere {
  editors: { id: string; name: string }[]
  /** The one that opens. */
  usual: string | null
  /** Why none can. */
  problem: string | null
}

/**
 * A terminal in the folder of a conversation, which is a part of Flab and never a tool. The requests
 * are in `crates/flab-core/src/http/terminals.rs`, and only this page may send them.
 */
export interface Terminal {
  id: string
  conversation: string
  /** The folder in which the shell started. */
  folder: string
  shell: string
  /** What the program in it calls it, or else the name of the shell. */
  title: string
  columns: number
  rows: number
  /** Only once the shell has ended by itself. It stays until it is closed. */
  ended?: ShellEnded
}

export type TerminalSize = Pick<Terminal, 'columns' | 'rows'>

export interface TerminalsHere {
  /** The oldest first. */
  terminals: Terminal[]
  /** How many one conversation can have. */
  most: number
}

export interface ShellEnded {
  code?: number
  signal?: number
}

/** What still runs from a terminal that was closed. Flab left it alone. */
export interface StillRunning {
  pid: number
  command: string
}

/** One event of the stream of a terminal’s output. */
export interface TerminalPiece {
  /** The bytes that were printed, in base64. It can be empty, and can end within a character. */
  data: string
  /** `from` for the next stream. */
  next: number
  /** So many bytes before these are lost, because more was printed than Flab keeps. */
  skipped?: number
  /** Printed before this stream began, so what the screen would answer to it isn’t typed. */
  replay?: boolean
  title: string
  columns: number
  rows: number
  ended?: ShellEnded
  /** The last piece: the terminal was closed. */
  closed?: { running: StillRunning[] }
}

export interface Talks {
  /** All of them, the newest first, with what each takes on the disk. */
  all(): Promise<{ conversations: ConversationSummary[]; more: boolean; left?: LeftOver[] }>
  /** This one as it is now. Nothing if nobody can say it. */
  one(id: string): Promise<Conversation | undefined>
  /** Only looks, and starts nothing. */
  editors(): Promise<EditorsHere>
  /**
   * Opens its folder in the editor with this id, which is the one that the button named. Only for a
   * press on Flab's own button, and never for a tool that asks.
   */
  openInEditor(id: string, editor: string | undefined): Promise<Outcome<{ editor: string }>>
  /** The terminals of a conversation. Only for Flab's own part of the page, never for a tool. */
  terminals(id: string): Promise<TerminalsHere>
  /** Starts a shell, so it is only for what a person pressed. */
  openTerminal(id: string, size: TerminalSize): Promise<Outcome<Terminal>>
  /** One at a time and in order, or the shell reads it in another one. */
  typeInto(terminal: string, data: string): Promise<Outcome<unknown>>
  sizeTerminal(terminal: string, size: TerminalSize): Promise<Outcome<unknown>>
  closeTerminal(terminal: string): Promise<Outcome<{ running: StillRunning[] }>>
  /**
   * Gives every piece from that byte on to `onPiece`, and waits for it before the next one. Ends
   * with the stream, and throws what went wrong.
   */
  followTerminal(
    terminal: string,
    from: number,
    signal: AbortSignal,
    onPiece: (piece: TerminalPiece) => Promise<void>,
  ): Promise<void>
  /** Whether there is surely no conversation with this id. */
  isGone(id: string): Promise<boolean>
  /** How far removing its private copy is. It only looks. Nothing if Flab doesn't say it. */
  copyRemoval(id: string): Promise<Removal | undefined>
  search(text: string): Promise<Found>
  /** Without `sure`, it only says what would be lost. */
  remove(id: string, how: How, sure?: string): Promise<Outcome<Removal>>
  engines(): Promise<Engines>
  /** Nothing for an engine that Flab can't ask. */
  engine(name: string): Promise<EngineCheck | null>
  where(product: string, repository?: string, from?: string): Promise<Where>
  /** Allows what prepares a private copy, as the person saw it. */
  allowPreparing(product: string, repository: string, content: string): Promise<Outcome<Preparing>>
  /** Takes that back. */
  withdrawPreparing(product: string, repository: string): Promise<Outcome<unknown>>
  /** Runs the commands on a copy that isn't prepared, or goes on without them. */
  prepare(id: string, without: boolean): Promise<Outcome<Chosen>>
  /** The same for your Flab repository, for a conversation without a product. */
  flabPlace(): Promise<Where>
  begin(talk: NewTalk): Promise<Talked>
  /** The exact text of each thing, as it is now. Changes nothing. */
  along(things: Ref[]): Promise<Carded>
  /** Files by the letters of their name or path. Changes nothing. */
  files(where: FilesIn, text: string): Promise<FoundFiles>
  /** With `add`, it goes into the turn that works, and the agent reads it between two steps. */
  write(
    id: string,
    text: string,
    key: string,
    along?: Card[],
    pictures?: string[],
    add?: boolean,
  ): Promise<Talked>
  /** Gives Flab a picture, so that a message can name it. */
  addPicture(name: string, picture: Blob, signal: AbortSignal): Promise<AddedPicture>
  /** Lets one go that no message names. If it doesn't arrive, Flab does that after a day. */
  dropPicture(id: string): Promise<void>
  /** One that a message of this conversation names, also one that waits. */
  picture(conversation: string, id: string): Promise<Blob>
  answer(id: string, request: string, answer: Answer): Promise<Talked>
  /** `turn` is the one that the person saw. With `send`, the messages that wait go out after it. */
  stop(id: string, turn: number, send: boolean): Promise<Talked>
  /** Stops this one agent and those below it. The others go on. */
  stopAgent(id: string, agent: string): Promise<Talked>
  /** Counts what the private copy holds. Changes nothing. */
  copy(id: string): Promise<InCopy>
  /** Commits, pushes and the pull request of a conversation. Never for a tool. */
  outward: {
    /** The steps so far. Asks nobody. */
    steps(id: string): Promise<GitStep[]>
    /** Changes nothing. With `onlyHere` it asks neither the remote nor GitHub. */
    look(id: string, wish: { branch?: string; onlyHere?: boolean }): Promise<Outcome<GitLook>>
    /** Each is one press of the person, for exactly what a look said. */
    commit(
      id: string,
      wish: { branch: string; files: string[]; message: string; seen: string },
    ): Promise<Outcome<GitStep>>
    push(id: string, wish: { branch: string; seen: string }): Promise<Outcome<GitStep>>
    pullRequest(
      id: string,
      wish: { branch: string; title: string; body: string; draft: boolean; seen: string },
    ): Promise<Outcome<GitStep>>
    /** Without a press, it reads again only for a while after one. */
    checks(id: string, press: boolean): Promise<Outcome<PullRequestChecks>>
    /** What others wrote goes along as cards, by its ids. */
    send(id: string, wish: { items: string[]; text: string; key: string }): Promise<Talked>
  }
  /** What “Next step” begins with. Changes nothing. */
  next(id: string): Promise<NextLook>
  /** Makes what the person pressed the button for. */
  make(id: string, next: NewNext): Promise<Outcome<Made>>
  /** Sends the message that asks the engine to write the text. */
  /** With `note`, the text is for a note of a product. */
  summarize(id: string, key: string, note?: boolean): Promise<Outcome<{ message: string }>>
  summary(id: string, message: string): Promise<Summary>
  /**
   * Takes back a message that waits, or something that was allowed. A `model` counts from the next
   * message on, and `null` chooses none any more. An empty `title` is none of your own.
   */
  change(
    id: string,
    change:
      | { take_back: string; mode?: string; model?: string; effort?: string }
      | { forget: string }
      | { works_on: string | null }
      | { model?: string | null; effort?: string; mode?: string }
      | { title: string },
  ): Promise<Talked>
  /** Goes back to before this message of the person, with the files that its turns changed. */
  goBack(id: string, before: string): Promise<Talked>
  /** Undoes a going back, until the next message. */
  undoBack(id: string, back: string): Promise<Talked>
  /**
   * Goes on in a second conversation, which it gives: from before this message, or else from now, and
   * while a turn runs from before that turn. The same `key` makes one only once.
   */
  goAside(id: string, wish: { key: string; before?: string | undefined }): Promise<Talked>
  /** The person doesn’t want this tool, as its agent shows it now. */
  putAway(id: string, tool: string, revision: number): Promise<Talked>
  /** The workspace that this conversation makes or changes. These throw what went wrong. */
  draft(id: string): Promise<DraftWorkspace>
  /** One step of the person. `turn` is the one that they saw. */
  changeDraft(
    id: string,
    change: { turn: number } & Record<string, unknown>,
  ): Promise<DraftWorkspace>
  /** All of it at once: the tools, and where they are. */
  keepDraft(
    id: string,
    wish: { turn: number; key: string } & Record<string, unknown>,
  ): Promise<KeptWorkspace>
  /** Undoes the last “Keep”, the tools and the arrangement together. */
  takeBackDraft(id: string, wish: { turn: number; key: string }): Promise<DraftWorkspace>
  /** Does what a person pressed a button for, through a connection. */
  press(connection: string, press: Press): Promise<Pressing>
}

interface Core {
  get(path: string): Promise<unknown>
  post(path: string, body: unknown): Promise<unknown>
  /** Sends bytes as they are. */
  give(path: string, body: Blob, signal: AbortSignal): Promise<unknown>
  /** An answer that goes on. */
  follow(path: string, signal: AbortSignal): Promise<Response>
  picture(conversation: string, id: string): Promise<PictureData>
  pathOf(...parts: string[]): string
}

export function talksOf({ get, post, give, follow, picture, pathOf }: Core): Talks {
  async function change(path: string, body: unknown): Promise<Talked> {
    try {
      const { taken_back, ...conversation } = (await post(path, body)) as Conversation & {
        taken_back?: TakenBack[]
      }
      return { result: 'done', conversation, ...(taken_back && { taken_back }) }
    } catch (error) {
      // Flab says no before it does anything. When it fails, it may have done a part.
      if (error instanceof Refusal && error.status < 500)
        return { result: 'refused', reason: error.message, conversation: error.conversation }
      return { result: 'unknown', reason: error instanceof Refusal ? error.message : undefined }
    }
  }
  const of = (id: string, what: string) => pathOf('conversations', id, what)
  const inRepository = (id: string, what: string) => pathOf('conversations', id, 'repository', what)
  async function outcome<T>(path: string, body: unknown): Promise<Outcome<T>> {
    try {
      return { result: 'done', value: (await post(path, body)) as T }
    } catch (error) {
      if (error instanceof Refusal && error.status < 500)
        return { result: 'refused', reason: error.message }
      return { result: 'unknown', reason: error instanceof Refusal ? error.message : undefined }
    }
  }

  return {
    engines: () => get('engines') as ReturnType<Talks['engines']>,
    engine: (name) => get(pathOf('engines', name)) as ReturnType<Talks['engine']>,
    where(product, repository, from) {
      const asked = new URLSearchParams({
        ...(repository && { repository }),
        ...(from && { from }),
      }).toString()
      const path = pathOf('products', product, 'place')
      return get(asked ? `${path}?${asked}` : path) as Promise<Where>
    },
    allowPreparing: (product, repository, content) =>
      outcome(pathOf('products', product, 'prepare', 'allow'), { repository, content }),
    withdrawPreparing: (product, repository) =>
      outcome(pathOf('products', product, 'prepare', 'withdraw'), { repository }),
    prepare: (id, without) => outcome(of(id, 'prepare'), { without }),
    flabPlace: () => get('flab-place') as Promise<Where>,
    files: (where, text) =>
      get(`files?${new URLSearchParams({ ...where, text })}`) as Promise<FoundFiles>,
    async along(things) {
      try {
        const made = (await post('along', { things })) as Omit<
          Carded & { result: 'done' },
          'result'
        >
        return { result: 'done', ...made }
      } catch (error) {
        if (error instanceof Refusal && error.status < 500)
          return { result: 'refused', reason: error.message }
        return { result: 'unknown' }
      }
    },
    all: () => get('conversations?sizes=true&limit=500') as ReturnType<Talks['all']>,
    one: (id) => (get(pathOf('conversations', id)) as Promise<Conversation>).catch(() => undefined),
    editors: () => get('editors') as Promise<EditorsHere>,
    openInEditor: (id, editor) => outcome(of(id, 'open-in-editor'), { editor }),
    terminals: (id) => get(of(id, 'terminals')) as Promise<TerminalsHere>,
    openTerminal: (id, size) => outcome(of(id, 'terminals'), size),
    typeInto: (terminal, data) => outcome(pathOf('terminals', terminal, 'input'), { data }),
    sizeTerminal: (terminal, size) => outcome(pathOf('terminals', terminal, 'size'), size),
    closeTerminal: (terminal) => outcome(pathOf('terminals', terminal, 'close'), {}),
    async followTerminal(terminal, from, signal, onPiece) {
      const attempt = new AbortController()
      const path = `${pathOf('terminals', terminal, 'output')}?from=${from}`
      const response = await follow(path, AbortSignal.any([signal, attempt.signal]))
      if (!response.body) return
      await readEvents(response.body, attempt, ({ data }) => data && onPiece(JSON.parse(data)))
    },
    async isGone(id) {
      try {
        await get(pathOf('conversations', id))
        return false
      } catch (error) {
        return error instanceof Refusal && error.status === 404
      }
    },
    async copyRemoval(id) {
      try {
        const { copy_removed, closing } = (await get(pathOf('conversations', id))) as Conversation
        if (copy_removed && !copy_removed.unfinished) return { done: true, left: copy_removed.left }
        // What was decided and isn't done is still being done.
        return copy_removed || closing ? { done: false, going_on: true } : { done: false }
      } catch (error) {
        // All of it is gone.
        return error instanceof Refusal && error.status === 404 ? { done: true } : undefined
      }
    },
    search: (text) =>
      get(`conversations/search?${new URLSearchParams({ text })}`) as Promise<Found>,
    remove: (id, how, sure) => outcome(of(id, how), { sure }),
    // What is undefined isn't sent.
    begin: (talk) => change('conversations', talk),
    copy: (id) => get(of(id, 'copy')) as Promise<InCopy>,
    outward: {
      steps: async (id) => ((await get(of(id, 'repository'))) as { steps: GitStep[] }).steps,
      look: (id, { branch, onlyHere }) =>
        outcome(inRepository(id, 'look'), { branch, only_here: onlyHere }),
      commit: (id, wish) => outcome(inRepository(id, 'commit'), wish),
      push: (id, wish) => outcome(inRepository(id, 'push'), wish),
      pullRequest: (id, wish) => outcome(inRepository(id, 'pull-request'), wish),
      checks: (id, press) => outcome(inRepository(id, 'checks'), { press }),
      send: (id, wish) => change(inRepository(id, 'send'), wish),
    },
    next: (id) => get(of(id, 'next')) as Promise<NextLook>,
    make: (id, next) => outcome(of(id, 'next'), next),
    summarize: (id, key, note) => outcome(of(id, 'summary'), { key, note }),
    summary: (id, message) =>
      get(pathOf('conversations', id, 'summary', message)) as Promise<Summary>,
    write: (id, text, key, along, pictures, add) =>
      change(of(id, 'messages'), { text, key, along, pictures, add }),
    goBack: (id, before) => change(of(id, 'back'), { before }),
    undoBack: (id, back) => change(pathOf('conversations', id, 'back', 'undo'), { back }),
    goAside: (id, wish) => change(of(id, 'aside'), wish),
    async addPicture(name, bytes, signal) {
      try {
        const added = await give(`pictures?${new URLSearchParams({ name })}`, bytes, signal)
        return { result: 'done', picture: added as Picture }
      } catch (error) {
        if (!(error instanceof Refusal)) return { result: 'unknown', again: true }
        // 400 is about the picture itself, and it won't be another one.
        const { message: reason, status } = error
        return { result: 'refused', reason, again: status === 409 || status >= 500 }
      }
    },
    dropPicture: (id) =>
      post(pathOf('pictures', id, 'remove'), {}).then(
        () => {},
        () => {},
      ),
    async picture(conversation, id) {
      const { mime, data } = await picture(conversation, id)
      return new Blob([data], { type: mime })
    },
    answer: (id, request, answer) => change(of(id, 'answer'), { request, ...answer }),
    stop: (id, turn, send) => change(of(id, 'stop'), { turn, send }),
    stopAgent: (id, agent) => change(of(id, 'stop-agent'), { agent }),
    change: (id, what) => change(of(id, 'change'), what),
    putAway: (id, tool, revision) => change(of(id, 'put-tool-away'), { tool, revision }),
    draft: (id) => get(of(id, 'workspace')) as Promise<DraftWorkspace>,
    changeDraft: (id, change) =>
      post(pathOf('conversations', id, 'workspace', 'change'), change) as Promise<DraftWorkspace>,
    keepDraft: (id, wish) =>
      post(pathOf('conversations', id, 'workspace', 'keep'), wish) as Promise<KeptWorkspace>,
    takeBackDraft: (id, wish) =>
      post(pathOf('conversations', id, 'workspace', 'take-back'), wish) as Promise<DraftWorkspace>,
    async press(connection, press) {
      try {
        return (await post(pathOf('connections', connection, 'change'), press)) as Pressing
      } catch (error) {
        // Flab says no before it sends anything. When it fails, it may have sent it.
        if (error instanceof Refusal && error.status < 500)
          return { result: 'refused', reason: error.message }
        return {
          result: 'unknown',
          reason: error instanceof Refusal ? error.message : 'Flab didn’t answer.',
        }
      }
    },
  }
}

const reason = 'The sample data has no engine to talk to.'
const refused = async (): Promise<Talked> => ({ result: 'refused', reason })

/** One press of a button of Flab's for a conversation elsewhere. See `http/connections.rs`. */
export interface Press {
  /** New for each press, and the same if it's sent again after it wasn't clear how it ended. */
  key: string
  change: ThereChange
  id: string
  text?: string
  question?: string
  question_text?: string
  open?: string[]
  again?: boolean
}

export type Pressing =
  | {
      result: 'done' | 'refused' | 'failed' | 'unknown'
      reason?: string
      when?: 'now' | 'next'
      wait?: number
      /** What is true now, if that is why. */
      now?: Partial<Pick<There, 'state' | 'word' | 'question' | 'open' | 'also'>>
    }
  /** Nothing happened. A person has to allow the connection first. */
  | { result: 'asks' }

/** For the sample data. */
export const noTalks: Talks = {
  engines: async () => ({
    engines: ['opencode'],
    default: 'opencode',
    about: { opencode: { title: 'OpenCode', looks_in_repository: false } },
  }),
  engine: async () => null,
  where: async (_, repository = 'example.com/receipts') => ({
    repositories: [repository],
    repository,
    folder: '/home/someone/receipts',
    commit: '4f1c2ab9d0e3f5a6b7c8d9e0f1a2b3c4d5e6f7a8',
    changed: [],
    included: [],
    in_folder: [],
  }),
  flabPlace: async () => ({
    repositories: [],
    repository: '',
    folder: '/home/someone/flab',
    changed: [],
    included: [],
    in_folder: [],
  }),
  begin: refused,
  all: async () => ({ conversations: [], more: false }),
  search: async () => ({ conversations: [], more: false }),
  one: async () => undefined,
  editors: async () => ({ editors: [], usual: null, problem: null }),
  openInEditor: async () => ({ result: 'refused', reason }),
  terminals: async () => ({ terminals: [], most: 0 }),
  openTerminal: async () => ({ result: 'refused', reason }),
  typeInto: async () => ({ result: 'refused', reason }),
  sizeTerminal: async () => ({ result: 'refused', reason }),
  closeTerminal: async () => ({ result: 'refused', reason }),
  followTerminal: async () => {},
  isGone: async () => false,
  copyRemoval: async () => undefined,
  remove: async () => ({ result: 'refused', reason }),
  copy: async () => ({ files: 0, added: 0, removed: 0 }),
  outward: {
    steps: async () => [],
    look: async () => ({ result: 'refused', reason }),
    commit: async () => ({ result: 'refused', reason }),
    push: async () => ({ result: 'refused', reason }),
    pullRequest: async () => ({ result: 'refused', reason }),
    checks: async () => ({ result: 'refused', reason }),
    send: refused,
  },
  next: async () => ({ title: '', text: '', answer: '', copy: null }),
  make: async () => ({ result: 'refused', reason }),
  summarize: async () => ({ result: 'refused', reason }),
  summary: async () => ({ state: 'failed', reason }),
  // Products have no notes here, and nobody asked for those.
  along: async (things) =>
    things.every(({ kind }) => kind === 'flab/note')
      ? { result: 'done', cards: [], left_out: [] }
      : { result: 'refused', reason },
  files: async () => ({ files: [], more: false }),
  write: refused,
  addPicture: async () => ({ result: 'refused', reason, again: false }),
  dropPicture: async () => {},
  picture: () => Promise.reject(new Error(reason)),
  answer: refused,
  stop: refused,
  stopAgent: refused,
  change: refused,
  putAway: refused,
  draft: () => Promise.reject(new Error(reason)),
  changeDraft: () => Promise.reject(new Error(reason)),
  keepDraft: () => Promise.reject(new Error(reason)),
  takeBackDraft: () => Promise.reject(new Error(reason)),
  goBack: refused,
  undoBack: refused,
  goAside: refused,
  press: async () => ({ result: 'refused', reason }),
  allowPreparing: async () => ({ result: 'refused', reason }),
  withdrawPreparing: async () => ({ result: 'refused', reason }),
  prepare: async () => ({ result: 'refused', reason }),
}
