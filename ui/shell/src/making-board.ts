/** What the page that makes something needs of the workspaces around it. */
import type { Ref } from '@forkline/flab-tool'
import type { Board, Opened, Tool } from './board.svelte.ts'
import type { Workspace } from './workspaces.ts'

export interface Boards {
  /** All that can be in a panel. */
  tools: readonly Tool[]
  /** What a panel shows that follows the top of the page. */
  about: Ref | null
  repository: Ref | null
  /** The one with this name as it is now, with what is yours. */
  find(name: string): Workspace | undefined
  /** The person wants to choose or do something else with this panel. */
  onMenu(board: Board, slot: Opened): void
}
