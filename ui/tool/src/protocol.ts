import type { EntryPart, Published, Ref, WaitingComment } from './model.ts'

/** What a tool may do, from its `extension.yaml`. Its name and where it's from are Flab's words. */
export interface Manifest {
  /**
   * `flab/` or `local/`, and the name of its folder. For one of somebody else, its author and
   * extension: `acme/tasks`, or `acme/tasks.board` if it has more than one tool.
   */
  name: string
  title: string
  /** Whether it comes with Flab, from the person's Flab repository, or from somebody else. */
  from: 'flab' | 'repository' | 'added'
  /** Whether it needs room next to others. One that selects something is narrow without it. */
  wide: boolean
  /** What it follows or is pinned to, with the kind of each. */
  inputs: Record<string, string>
  /** The input with the conversation that the person talks in below the tool. */
  talks: string | null
  /** What other tools can follow, with the kind of each. */
  selects: Record<string, string>
  reads: string[]
  /** Kinds that tools added, which this one may create, change and remove. */
  writes: string[]
  requests: string[]
  /** What it may publish, and what it wants to hear. */
  events: string[]
  listens: string[]
  /** What it may run on this computer, with the text of each. */
  commands: Record<string, string>
  /** What can be set, in the order of its file. */
  settings?: SettingDefinition[]
}

/** One line of text, or one of some choices, of which the first is the usual one. */
export interface SettingDefinition {
  name: string
  title: string
  /** An example. */
  hint?: string
  /** What to choose and why, in a sentence or two. */
  advice?: string
  /** It can be empty. */
  optional?: boolean
  choices?: string[]
}

/** The value of each setting that a tool declares, and empty without one. */
export type Settings = Record<string, string>

/** Everything a page needs to look like the rest of Flab. */
export interface Theme {
  id: string
  scheme: 'light' | 'dark'
  /** CSS variables with their values, such as `--flab-text`. Every theme has the same ones. */
  variables: Record<string, string>
  typefaces: Typeface[]
}

export interface Typeface {
  family: string
  /** A range, such as `100 900`. */
  weight: string
  /** The characters it covers, as in CSS `unicode-range`. */
  range: string
  /** A WOFF2 file. */
  data: ArrayBuffer
}

/**
 * `binding` changes every time the input points at something else, and every time something changed
 * that the tool has read with the last one.
 */
export interface Bound {
  binding: number
  ref: Ref | null
}

/** Sent once by the shell to the tool's window, together with the port for everything else. */
export interface Start {
  theme: Theme
  inputs: Record<string, Bound>
  /** What Flab already selected for this tool, such as the run that was just started. */
  selections?: Record<string, Ref | null>
  /** The panel gets as high as what the tool shows, so the tool says how high that is. */
  flows?: boolean
  /** Only those of this tool. */
  settings?: Settings
}

export type FromShell =
  | { type: 'input'; name: string; bound: Bound }
  /** Flab selected something in the name of this tool. */
  | { type: 'selected'; name: string; ref: Ref | null }
  | { type: 'theme'; theme: Theme }
  /** The person or the file changed what is set. */
  | { type: 'settings'; settings: Settings }
  /** What the person wrote in this tool on the conversation of an input, and didn't send yet. */
  | { type: 'comments'; name: string; comments: WaitingComment[] }
  /** Something that a tool published. Only what is in `listens`. */
  | { type: 'event'; event: Published }
  | { type: 'ping' }
  /** What a command printed just now. The next piece comes after `got`, so that nothing piles up. */
  | { type: 'text'; id: number; text: string }
  /** What is new in something that the tool follows. The next ones come after `got`, too. */
  | { type: 'parts'; id: number; parts: EntryPart[] }
  /** The person wants to choose a part of the page, or doesn't want to any more. */
  | { type: 'point'; on: boolean }
  /** The person wants to find words in what the tool shows. Only if it said that it `finds`. */
  | { type: 'find' }
  /** The person wants to see this entry of the conversation that the tool shows. */
  | { type: 'go'; at: number }
  | { type: 'reply'; id: number; value: unknown }
  | { type: 'error'; id: number; message: string }

/** The input that every tool has without naming it. It never points at anything. */
export const noInput = ''

/**
 * What a tool sends to the window of the page, and not through its port, right before it asks for an
 * address. It says nothing. It only lets the page use the press, which WebKit wants for a new window.
 */
export const pressed = 'flab:pressed'

/** What an action needs besides its target, and what a command needs. */
export type ActionValues = Record<string, string | number>

/** `mime` is one of those that Flab takes, never what a file says of itself. */
export interface PictureData {
  mime: string
  data: ArrayBuffer
}

/** `agent` is the id of one, or `all`. Without it, it is the main one. */
export interface WhichEntries {
  limit?: number
  agent?: string
}

/**
 * Requests get exactly one reply, except those that read with an old binding, which get none.
 *
 * `input` is the one that `binding` belongs to. With it, an old binding is fine as long as the input
 * still points at the same thing. That is for what never changes or only grows.
 */
export type Request =
  /** `offset` is where to start, in bytes. Only for evidence, as `input`. */
  | { type: 'read'; id: number; input?: string; binding: number; ref: Ref; offset?: number }
  | ({
      type: 'entries'
      id: number
      input: string
      binding: number
      ref: Ref
      before?: number
    } & WhichEntries)
  /**
   * What is new comes in messages of the type `parts`, until the input points at something else or
   * a `stop` with the same `id`.
   */
  | {
      type: 'follow'
      id: number
      input: string
      binding: number
      ref: Ref
      after: string
      agent?: string
    }
  /** The bytes of a picture of a message, as a `PictureData`. Only for Flab's own tool. */
  | { type: 'picture'; id: number; input: string; binding: number; ref: Ref; picture: string }
  /** What a turn of a conversation changed, or without `turn` all of it. */
  | { type: 'changes'; id: number; input: string; binding: number; ref: Ref; turn?: number }
  | { type: 'list'; id: number; binding: number; kind: string; of: Ref | null }
  /** Every change of a work item. */
  | { type: 'history'; id: number; binding: number; ref: Ref }
  /** The notes of a goal, with their versions. */
  | { type: 'notes'; id: number; binding: number; ref: Ref; before?: number }
  /** `json` is a query as in `query.ts`. */
  | { type: 'query'; id: number; binding: number; json: string }
  | { type: 'select'; id: number; name: string; ref: Ref | null }
  /** Selects in the tool that `input` follows. The answer says whether there is one. */
  | { type: 'choose'; id: number; input: string; ref: Ref | null }
  | { type: 'act'; id: number; action: string; target: Ref; values?: ActionValues }
  /** Goes to where Flab shows this thing. The answer says whether it did. */
  | { type: 'show'; id: number; ref: Ref }
  /** Shows a web address to the person, who can open it. The answer says whether they did. */
  | { type: 'open'; id: number; address: string }
  /** `json` is an object, here and below. `as` is the id of the new thing, if it has one already. */
  | { type: 'create'; id: number; kind: string; json: string; as?: string }
  | { type: 'change'; id: number; ref: Ref; revision: number; json: string }
  | { type: 'remove'; id: number; ref: Ref; revision: number }
  | { type: 'publish'; id: number; event: string; about: Ref; json: string }
  /** What was published before, of one name or of all in `listens`. */
  | { type: 'events'; id: number; name: string | null }
  | { type: 'describe'; id: number; kind: string }
  /**
   * Runs a command that the tool names. One with a `binding` ends when its input moves on. The
   * message `stop` with the same `id` ends it earlier. With `follow`, what it prints arrives in
   * messages of the type `text`.
   */
  | {
      type: 'run'
      id: number
      command: string
      values: ActionValues
      binding?: number
      follow?: boolean
    }
  | { type: 'load'; id: number; key: string }
  | { type: 'save'; id: number; key: string; json: string }

/**
 * `commands` asks for the command palette, and `new-work` for the field that makes a work item. Only
 * the tool that has the keyboard gets them. `terminal` asks to show or hide the terminal, and only
 * one of Flab's own tools gets that.
 */
export type FromTool =
  | { type: 'alive' }
  | { type: 'commands' }
  | { type: 'new-work'; below?: Ref }
  /** It can find words in what it shows, when the person asks for that outside of it. */
  | { type: 'finds' }
  | { type: 'terminal' }
  /** How high the page is, in pixels. Only if the panel `flows`. */
  | { type: 'height'; height: number }
  /** An error in the tool's code that nothing caught. */
  | { type: 'failed'; message: string; stack: string }
  /** Ends a command or a `follow`, which still gets a reply. */
  | { type: 'stop'; id: number }
  /** It's ready for the next `text` or `parts` of this request. */
  | { type: 'got'; id: number }
  /** What the person chose. Nothing if they changed their mind. */
  | { type: 'pointed'; part: Part | null }
  | Request

/** A part of a tool's page. All of it is from the tool, so Flab shows it as text and trusts nothing. */
export interface Part {
  /** The name of a block, such as `table`, or of an element, such as `button`. */
  what: string
  isBlock: boolean
  label: string
  /** What is written there. */
  text: string
  /** Where the tool made it, as in an error. Empty if nobody knows. */
  stack: string
}

export const mostOfAPart = { what: 100, label: 200, text: 1_000, stack: 10_000 }

/** The longest message and stack of an error that the shell takes. */
export const mostOfAnError = { message: 1_000, stack: 10_000 }

/** Ctrl+K, or ⌘K on a Mac. It opens the palette from the shell and from any tool. */
export const opensCommands = (event: KeyboardEvent) => isWithControl(event, 'k')

/** Ctrl+I, or ⌘I on a Mac. It opens the field for a new work item, also from any tool. */
export const opensNewWork = (event: KeyboardEvent) => isWithControl(event, 'i')

/** Ctrl+F, or ⌘F on a Mac. It finds words in a tool that can do that, also from the shell. */
export const opensFind = (event: KeyboardEvent) => isWithControl(event, 'f')

/**
 * Ctrl+`, which shows and hides the terminal: the key above Tab, or whatever types that character.
 * Shells and browsers leave it alone. On a Mac it is Ctrl too, because ⌘` goes to another window.
 */
export const opensTerminal = (event: KeyboardEvent) =>
  event.ctrlKey &&
  !event.metaKey &&
  !event.altKey &&
  !event.shiftKey &&
  (event.code === 'Backquote' || event.key === '`')

const isWithControl = (event: KeyboardEvent, key: string) =>
  (event.ctrlKey || event.metaKey) &&
  !event.altKey &&
  !event.shiftKey &&
  event.key.toLowerCase() === key
