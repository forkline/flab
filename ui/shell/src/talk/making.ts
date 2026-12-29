import type { Wish } from './wish.svelte.ts'

/**
 * The part below a conversation is on the page that makes a tool. A new one begins without a product,
 * for that, and the page shows beside it what the agent made.
 */
export interface Making {
  /** The folder of the tool to change. Missing for a new one. */
  tool?: string | undefined
  /** The name of the workspace that it is about. Missing if the agent may make a new one. */
  workspace?: string | undefined
  /** What the person wrote for it before the first message has a name of its own. */
  draft: string
  /** With the engine and the model that make tools. The page sees in it whether they can. */
  wish: Wish
  /** What the empty field says. */
  asks: string
  /** For “Point”, which chooses a part of the tool beside it. */
  point: { on: boolean; can: boolean; press(): void }
}
