/** Setup: what Flab still needs from a person. See `docs/decisions/0102`. */
import type { Program } from './connections.ts'

export interface ReadyEngine {
  name: string
  command: string[]
  /** The program that it needs, by its name. */
  program: string | null
  /** Where that program is. */
  path: string | null
  /** The program that it needs, if that isn't on this computer. */
  missing: string | null
  /** How to get the missing one. */
  install: string | null
  /** `settings.json` says its command. Otherwise Flab found it or has it built in. */
  in_file: boolean
  may: string
  /** The one of a new conversation. */
  default: boolean
  /** What the last try said, if the command is still the same. */
  tried: Tried | null
}

export interface Tried {
  command: string[]
  /** When it was tried. */
  at: string
  ok: boolean
  /** What it last said it uses, also before a try that failed. */
  model: string | null
  deleted: boolean
  /** Why it didn't answer, in one sentence. */
  said: string | null
  /** What Flab and the engine said then, without repeated lines. */
  details: string | null
}

export interface ReadyProduct {
  name: string
  repository: string | null
  folder: string | null
  /** The names of its checks. */
  checks: string[]
  /** The same checks with their commands. */
  check_commands: Check[]
  /** The factory that runs on it unless another one is chosen. */
  factory: { name: string; commit: string } | null
  /** How many automations Flab starts for it. */
  automations: number
  /** How many that start elsewhere it names. */
  elsewhere: number
  /** Its `product.yaml`. */
  file: string
  problem: string | null
}

export interface ReadyConnection {
  name: string
  title: string
  /** Its connector, if its files can be read far enough to tell. */
  uses: string | null
  /** The person turned the shared one off. */
  off: boolean
  /** The titles of the settings that nobody has said yet. */
  lacks: string[]
  /** Flab may only ask it after a yes, which it doesn't have. */
  waits_for_yes: boolean
  /** What is wrong with its files, and what to do. */
  problem: string | null
  /** The shared file, or else the person's own. */
  file: string
}

export interface ReadyConnector {
  name: string
  title: string
  /** It comes with Flab. */
  builtin: boolean
  /** What it gives, such as `flab/ticket`. */
  kinds: string[]
  programs: Program[]
  problem: string | null
}

export type SettingName =
  | 'conversation.engine'
  | 'conversation.model'
  | 'tool_maker.engine'
  | 'tool_maker.model'
  | 'idle_minutes'
  | 'daily_file'

/** The daily file, with words of its own for the headings. */
export interface DailyFile {
  path: string
  agenda?: string
  tasks?: string
}

/** A name of an engine or a model, minutes (`null` is never), or the daily file. */
export type SettingData = string | number | DailyFile | null

export interface SettingValue {
  /** What is in effect. */
  value: SettingData
  /** `settings.json` says it. Otherwise it is the usual one. */
  set: boolean
  usual: SettingData
}

/** To undo it, set `old.value`, or the usual one if `old.set` is false. */
export interface SettingChange {
  name: SettingName
  old: SettingValue
  new: SettingValue
  /** The model or engine that was changed with it. */
  also?: SettingChange
}

export type SettingTo = ({ value: SettingData } | { usual: true }) & {
  /** What the file has to say still, or nothing is written. For taking a change back. */
  was?: { set: boolean; value: SettingData }
}

export type NewSetting = SettingTo & {
  name: SettingName
  /** For an engine and its model: the other one, to take a change of both back. */
  also?: SettingTo
}

export interface ReadyMenu {
  /** Flab's entry is there. */
  added: boolean
  /** The program that it starts. */
  program: string | null
  /** The file of the entry. */
  file: string
  /** Why Flab can't add it, and what to do. */
  problem: string | null
}

export interface ReadyState {
  flab: string | null
  flab_problem: string | null
  suggested_flab: string
  git: {
    name: string | null
    email: string | null
    /** The file of Git's settings that says each. */
    name_from: string | null
    email_from: string | null
    ok: boolean
  }
  engines: ReadyEngine[]
  products: ReadyProduct[]
  missing_engines: string[]
  settings: { file: string; values: Record<SettingName, SettingValue> }
  connections: ReadyConnection[]
  /** Everything that can be connected, also what has no connection yet. */
  connectors: ReadyConnector[]
  /** Flab in the applications menu. `null` where there is no desktop with one. */
  menu: ReadyMenu | null
  steps: { product: boolean; talked: boolean; ran: boolean; closed: boolean }
  complete: boolean
}

export interface Check {
  name: string
  command: string
}

export interface FolderLook {
  folder: string
  name: string
  repository: string
  /** The product that names this repository already. */
  product: string | null
  checks: (Check & { from: string; on: boolean })[]
  hints: string[]
}

export type Wish =
  | { what: 'flab'; folder: string }
  | { what: 'git_name'; name: string; email: string }
  | { what: 'product'; folder: string; name: string; checks: Check[] }
  | { what: 'locate'; repository: string; folder: string }
  | {
      what: 'change_product'
      product: string
      /** All of its checks, as they should be. Left alone if this is missing. */
      checks?: Check[]
      /** A factory's name or `name@commit`, or `null` for none. Left alone if this is missing. */
      factory?: string | null
    }
  | { what: 'engine'; engine: string }
  | { what: 'first_run'; product: string; engine: string; model: string }

export interface ReadyPlan {
  agree: string
  says: string[]
  files: { path: string; diff: string }[]
}

export type ReadyChange = { result: 'plan'; plan: ReadyPlan } | { result: 'done'; factory?: string }

/** Only Flab's own page can ask for any of these. */
export interface Ready {
  state(): Promise<ReadyState>
  folders(typed: string): Promise<string[]>
  look(folder: string): Promise<FolderLook>
  /**
   * The product that has this folder, or one above it, for a folder that an address named. Flab
   * only compares it as text, so nothing at it is read.
   */
  productAt(folder: string): Promise<string | null>
  /** The plan of a wish, or with its `agree` the change. */
  change(wish: Wish, agree?: string): Promise<ReadyChange>
  tryEngine(name: string): Promise<unknown>
  /** One value of `settings.json`, in one step. */
  set(setting: NewSetting): Promise<SettingChange>
  /**
   * Adds Flab to the applications menu, or takes it out. `left` says which files stay, because they
   * aren't Flab's.
   */
  menu(add: boolean): Promise<{ removed: boolean; left: string[] }>
  closeSteps(): Promise<void>
}
