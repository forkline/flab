/** Setup: what Flab still needs from a person. See `docs/decisions/0102`. */
import type { Program } from './connections.ts'

export interface ReadyEngine {
  name: string
  /** As people know it. */
  title: string
  /** Of those that Flab offers by itself, the one with the smallest is begun with. */
  rank?: number
  /** Where its documentation says how to change what it asks first. */
  asks_link?: string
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

/** One model that an engine offers. Every text in it is the engine's, and so a stranger's. */
export interface Model {
  /** What the engine calls it, and what is sent back to choose it. */
  value: string
  name: string
  group?: string
  description?: string
  /** How much effort it can take, as far as the engine said it, from little to much. */
  efforts?: Effort[]
  /** The level that it takes if nobody chooses one. */
  usual_effort?: string
}

/** A level of effort, as an engine calls it. */
export interface Effort {
  value: string
  name: string
}

/** The models of one engine, as Flab last heard them. They can be old or incomplete. */
export interface EngineModels {
  /** The usual one of this engine, for a new conversation that names none. */
  usual: string | null
  /** When Flab heard the rest. `null` if it never did. */
  at: string | null
  /** The name and version that the engine gave for itself then. */
  version: string | null
  /** Whether it lets a model be chosen. `null` if Flab never heard it. */
  choice: boolean | null
  /** The one that the engine uses unless somebody chooses another. */
  own: string | null
  models: Model[]
  /** The engine sent more than Flab keeps. */
  more: boolean
}

/** What came of asking an engine anew. */
export interface AskedModels {
  ok: boolean
  /** Why it didn't answer, in one sentence. */
  said: string | null
  /** As Flab has it now. Without an answer, as it was before. */
  engine: EngineModels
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
  | 'editor'
  | 'task_lists'
  | 'notifications'

/**
 * The usual model of an engine. Its `usual` is what an older `conversation.model` says for that
 * engine, or `null` for the engine's own.
 */
export type ModelName = `models.${string}`

/** The keys of an action of Flab. See `keys.ts`. */
export type KeyName = `keys.${string}`

/** The daily file, with words of its own for the headings. */
export interface DailyFile {
  path: string
  agenda?: string
  tasks?: string
}

/** A name of an engine or a model, minutes (`null` is never), a yes or no, or the daily file. */
export type SettingData = string | number | boolean | DailyFile | null

export interface SettingValue {
  /** What is in effect. */
  value: SettingData
  /** `settings.json` says it. Otherwise it is the usual one. */
  set: boolean
  usual: SettingData
}

/** To undo it, set `old.value`, or the usual one if `old.set` is false. */
export interface SettingChange {
  name: SettingName | ModelName | KeyName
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
  name: SettingName | ModelName | KeyName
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
  settings: {
    file: string
    /** With one `models.<engine>` for each engine. */
    values: Record<SettingName, SettingValue> & Record<ModelName, SettingValue | undefined>
    /** `keys` as the file has it, which can be anything, or `null`. */
    keys: unknown
  }
  connections: ReadyConnection[]
  /** Everything that can be connected, also what has no connection yet. */
  connectors: ReadyConnector[]
  /** Flab in the applications menu. `null` where there is no desktop with one. */
  menu: ReadyMenu | null
  /** A folder dialog can open on the computer that runs Flab. */
  choose_folder: boolean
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
  /** Without `model`, the usual one of the engine. A factory names one, so without either, no. */
  | { what: 'first_run'; product: string; engine: string; model?: string }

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
  /**
   * Has a folder dialog open on the computer that runs Flab, beginning at `start`, and waits for
   * the person: the path of the folder, or `null` if nothing was chosen. Aborting ends the dialog.
   */
  chooseFolder(start: string, signal: AbortSignal): Promise<string | null>
  look(folder: string): Promise<FolderLook>
  /**
   * The product that has this folder, or one above it, for a folder that an address named. Flab
   * only compares it as text, so nothing at it is read.
   */
  productAt(folder: string): Promise<string | null>
  /** The plan of a wish, or with its `agree` the change. */
  change(wish: Wish, agree?: string): Promise<ReadyChange>
  tryEngine(name: string): Promise<unknown>
  /** The models of each engine, by its name. Starts nothing. */
  models(): Promise<Record<string, EngineModels>>
  /**
   * Has the engine open a session to say its models, and deletes it. Nothing is asked of a model.
   * Refused while that engine is being asked already.
   */
  askModels(name: string): Promise<AskedModels>
  /** One value of `settings.json`, in one step. */
  set(setting: NewSetting): Promise<SettingChange>
  /**
   * Adds Flab to the applications menu, or takes it out. `left` says which files stay, because they
   * aren't Flab's.
   */
  menu(add: boolean): Promise<{ removed: boolean; left: string[] }>
  closeSteps(): Promise<void>
}
