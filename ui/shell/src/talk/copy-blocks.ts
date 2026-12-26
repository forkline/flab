import type { AgentBlocks } from '../api.ts'

/**
 * Puts into the clipboard only what tells an agent elsewhere about `flab` blocks, and says how that
 * went.
 */
export async function copyInstruction(blocks: AgentBlocks) {
  try {
    const { instruction } = await blocks.read()
    await navigator.clipboard.writeText(instruction)
    return 'Copied.'
  } catch {
    return 'Flab couldn’t copy it.'
  }
}
