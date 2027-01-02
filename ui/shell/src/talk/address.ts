/**
 * The address of a conversation: `#work/conversation/<id>`, and `#work/there/<connection>/<id>` for one
 * that goes on elsewhere. A part after that is for a place in the conversation, and isn't read yet.
 * Anybody can write an address, so all that comes from one is an id that Flab is asked for. See
 * `docs/decisions/0061-a-conversation.md#its-address`.
 */
import type { Ref } from '@forkline/flab-tool'
import { elsewhere, isThere } from './there.ts'

const here = 'conversation'
const kind = 'flab/conversation'

/** What comes after the `#`. */
export const addressOf = (workspace: string, ref: Ref) =>
  [workspace, ...(isThere(ref) ? [elsewhere, ref.connection] : [here]), ref.id]
    .map(encodeURIComponent)
    .join('/')

/** The conversation that is named after the workspace, or nothing if that isn't the address of one. */
export function talkAt([what, first, second]: readonly string[]): Ref | undefined {
  if (what === here && first) return { connection: 'local', kind, id: first }
  // `local` is this computer, and has its own word.
  if (what === elsewhere && first && first !== 'local' && second)
    return { connection: first, kind, id: second }
}
