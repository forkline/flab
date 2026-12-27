/** What the parts of Setup share. */
import type { Ready, ReadyState, SettingChange } from '../ready.ts'
import type { Wisher } from './now.svelte.ts'

export interface Page {
  readonly now: ReadyState
  readonly ready: Ready
  readonly wisher: Wisher
  /** The one form that was opened from a row, so that there is never more than one. */
  readonly open: string | undefined
  /** The folder that an address gave for a new product. Empty if none did. */
  readonly folder: string
  /** The engine that is being checked. */
  readonly trying: string | undefined
  /** The engine that was just chosen for new conversations, which can be undone. */
  readonly used: { name: string; change: SettingChange } | undefined
  toggle(key: string): void
  close(): void
  /** Leads to a part of this page: what is to do there, or else its row. */
  go(part: string): void
  check(engine: string): Promise<void>
  useEngine(engine: string): Promise<void>
  /** For the engine that makes tools. */
  useMaker(engine: string): Promise<void>
  undoUse(): Promise<void>
  lookAgain(): Promise<void>
}
