/**
 * Extensions that somebody else wrote, as `/api/added` gives them. See
 * `crates/flab-core/src/tools/added` and `docs/decisions/0072-what-an-extension-is-made-of.md#adding`.
 */
import type { Problem } from './api.ts'

/** Something that starts on this computer, and can do whatever the person can. */
export interface Starts {
  name: string
  text: string
  /** The code chooses what the program is told to do. */
  chooses: boolean
  values: string[]
  files: string[]
  environment: string[]
  follows: boolean
  seconds?: number
}

export interface AddedPart {
  kind: 'tool' | 'panel' | 'connector'
  name: string
  title: string
  reads: string[]
  changes: string[]
  reaches: string[]
  commands: Starts[]
  adds: string[]
  says: string[]
}

export interface AddedExtension {
  name: string
  from: string
  here: boolean
  commit: string
  tag: string | null
  content: string
  folder: string
  parts: AddedPart[]
  runs_programs: boolean
  not_added: { what: string; path: string; why: string }[]
  left_out: [path: string, what: string][]
  says: string[]
  /** There is one already, and this is what would change. */
  before?: Before
}

/** What an update changes. */
export interface Before {
  commit: string
  tag: string | null
  diff: string
  /** What it can do now and couldn't. */
  asks_again: string[]
  /** The commands that are the same and start other content, such as a changed script. */
  runs_other: string[]
}

/** One that has another version now. */
export interface Updated {
  name: string
  before: Before
  commit: string
  tag: string | null
  /** What to send to have the version from before again. A folder has only one. */
  back?: AddedWish
}

export interface Broken {
  name: string
  from: string
  commit: string | null
  problems: Problem[]
}

export interface AddedPlan {
  folder: string
  files: string[]
  diff: string
  /** The words of the commit. There is none for the list of this computer. */
  commit: string | null
  notes: string[]
}

export type AddedWish =
  | { do: 'add'; what: string; tag?: string | null; agree?: string }
  | { do: 'new'; agree?: string }
  | { do: 'update'; name: string; to?: string; tag?: string | null; agree?: string }
  | { do: 'remove' | 'mine'; name: string; agree?: string }

export interface AddedQuestion {
  of: AddedExtension[]
  broken?: Broken[]
  plan?: AddedPlan
  agree: string
  /** What to send for a yes, as it is. */
  again: AddedWish
}

export type AddedAnswer =
  | { result: 'asks'; question: AddedQuestion }
  | { result: 'broken'; broken: Broken[] }
  | { result: 'same' }
  | { result: 'done'; names: string[]; commit: string | null; updated: Updated[] }

export interface AddedListed {
  name: string
  from: string
  here: boolean
  commit: string
  tag: string | null
  state: 'on' | 'off' | 'new' | 'changed' | 'other'
  used: string | null
  has: string[]
}

export interface AddedList {
  list: AddedListed[]
  problems: Problem[]
  safe: boolean
}

export interface Added {
  list(): Promise<AddedList>
  /** Changes nothing without `agree` for what the person saw. It can take two minutes. */
  change(wish: AddedWish): Promise<AddedAnswer>
}
