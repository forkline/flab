/** "Get ready": what Flab still needs from a person. See `docs/decisions/0102`. */

export interface ReadyEngine {
  name: string
  /** The program that it needs, if that isn't on this computer. */
  missing: string | null
  may: string
  /** The one of a new conversation. */
  default: boolean
  tried: { ok: boolean; model: string | null; deleted: boolean; said: string | null } | null
}

export interface ReadyProduct {
  name: string
  repository: string | null
  folder: string | null
  checks: string[]
  problem: string | null
}

export interface ReadyState {
  flab: string | null
  flab_problem: string | null
  suggested_flab: string
  git: { name: string | null; email: string | null; ok: boolean }
  engines: ReadyEngine[]
  products: ReadyProduct[]
  missing_engines: string[]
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
  /** The plan of a wish, or with its `agree` the change. */
  change(wish: Wish, agree?: string): Promise<ReadyChange>
  tryEngine(name: string): Promise<unknown>
  closeSteps(): Promise<void>
}
